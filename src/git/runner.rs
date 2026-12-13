use std::ffi::OsString;
use std::io::Read;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, TerminateJobObject,
};
use windows::core::PCWSTR;

use crate::error::AppError;
use crate::log::Logger;
use crate::paths::AppPaths;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LogMode {
    Always,
    OnError,
    Silent,
}

pub struct GitCall {
    pub args: Vec<OsString>,
    pub repo: bool,
    pub work_tree: bool,
    pub literal: bool,
    pub config: Vec<(String, String)>,
    pub label: String,
    pub log: LogMode,
    pub ok_codes: &'static [i32],
    pub stdin: Vec<u8>,
    pub timeout: Option<Duration>,
    pub cancel: Option<Arc<AtomicBool>>,
}

impl GitCall {
    pub fn new(args: impl IntoIterator<Item = impl Into<OsString>>) -> Self {
        Self {
            args: args.into_iter().map(Into::into).collect(),
            repo: true,
            work_tree: true,
            literal: false,
            config: Vec::new(),
            label: String::new(),
            log: LogMode::Always,
            ok_codes: &[0],
            stdin: Vec::new(),
            timeout: None,
            cancel: None,
        }
    }

    pub fn repo(mut self, on: bool) -> Self {
        self.repo = on;
        self
    }

    pub fn worktree(mut self, on: bool) -> Self {
        self.work_tree = on;
        self
    }

    pub fn literal(mut self) -> Self {
        self.literal = true;
        self
    }

    pub fn config(mut self, key: &str, value: &str) -> Self {
        self.config.push((key.to_string(), value.to_string()));
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn log(mut self, mode: LogMode) -> Self {
        self.log = mode;
        self
    }

    pub fn ok_codes(mut self, codes: &'static [i32]) -> Self {
        self.ok_codes = codes;
        self
    }

    pub fn stdin(mut self, bytes: Vec<u8>) -> Self {
        self.stdin = bytes;
        self
    }

    pub fn timeout(mut self, limit: Duration) -> Self {
        self.timeout = Some(limit);
        self
    }

    pub fn cancel(mut self, flag: Arc<AtomicBool>) -> Self {
        self.cancel = Some(flag);
        self
    }
}

pub struct GitOutput {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl GitOutput {
    pub fn stdout_text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    pub fn stderr_text(&self) -> String {
        String::from_utf8_lossy(&self.stderr).into_owned()
    }

    pub fn stdout_trimmed(&self) -> String {
        self.stdout_text().trim().to_string()
    }
}

pub struct GitRunner {
    exe: PathBuf,
    project: Mutex<Option<PathBuf>>,
    global_config: PathBuf,
    template: PathBuf,
    temp: PathBuf,
    log: Logger,
    lock: Mutex<()>,
}

impl GitRunner {
    pub fn new(paths: &AppPaths, log: Logger) -> Self {
        Self {
            exe: paths.git_exe.clone(),
            project: Mutex::new(None),
            global_config: paths.gitconfig.clone(),
            template: paths.git_template.clone(),
            temp: paths.tmp.clone(),
            log,
            lock: Mutex::new(()),
        }
    }

    pub fn set_project(&self, path: Option<PathBuf>) {
        *self.project.lock().unwrap_or_else(|err| err.into_inner()) = path;
    }

    pub fn project(&self) -> Option<PathBuf> {
        self.project
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .clone()
    }

    pub fn git_dir(&self) -> Option<PathBuf> {
        self.project().map(|path| path.join(".git"))
    }

    pub fn repo_exists(&self) -> bool {
        self.git_dir().is_some_and(|dir| dir.join("HEAD").is_file())
    }

    pub fn marker_exists(&self, name: &str) -> bool {
        self.git_dir().is_some_and(|dir| dir.join(name).exists())
    }

    /// Lệnh duy nhất không kèm `--git-dir` và `--work-tree`.
    pub fn show_toplevel(&self, dir: &Path) -> Result<Option<PathBuf>, AppError> {
        if !dir.is_dir() {
            return Ok(None);
        }
        let call = GitCall::new(["rev-parse", "--show-toplevel"])
            .repo(false)
            .worktree(false)
            .log(LogMode::Silent)
            .ok_codes(&[0, 128]);
        let output = self.execute(call, Some(dir.to_path_buf()))?;
        if output.code != 0 {
            return Ok(None);
        }
        let text = output.stdout_trimmed();
        if text.is_empty() {
            Ok(None)
        } else {
            Ok(Some(PathBuf::from(text)))
        }
    }

    pub fn run(&self, call: GitCall) -> Result<GitOutput, AppError> {
        self.execute(call, None)
    }

    fn execute(&self, call: GitCall, cwd: Option<PathBuf>) -> Result<GitOutput, AppError> {
        if !self.exe.is_file() {
            return Err(AppError::GitMissing);
        }
        let _guard = self.lock.lock().unwrap_or_else(|err| err.into_inner());
        let project = self
            .project
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .clone();
        if cwd.is_none() && (call.repo || call.work_tree) {
            let Some(project) = project.as_ref() else {
                return Err(AppError::Message("work-tree".into()));
            };
            if call.repo && !project.join(".git").exists() {
                return Err(AppError::Message("work-tree".into()));
            }
        }
        let started = Instant::now();
        loop {
            let (output, recorded) = self.spawn(&call, cwd.as_deref(), project.as_deref())?;
            let locked = output.code != 0 && index_lock(&output.stderr_text());
            if locked && started.elapsed() < Duration::from_secs(2) {
                std::thread::sleep(Duration::from_millis(150));
                continue;
            }
            if locked {
                self.write_log(&call, &recorded, &output);
                return Err(AppError::GitBusy);
            }
            self.write_log(&call, &recorded, &output);
            return Ok(output);
        }
    }

    fn spawn(
        &self,
        call: &GitCall,
        cwd: Option<&Path>,
        project: Option<&Path>,
    ) -> Result<(GitOutput, Vec<String>), AppError> {
        let mut cmd = Command::new(&self.exe);
        cmd.stdin(if call.stdin.is_empty() {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        } else {
            cmd.current_dir(&self.temp);
        }
        self.apply_env(&mut cmd);
        let mut recorded = Vec::new();
        if cwd.is_none() {
            if call.repo {
                if let Some(project) = project {
                    push_arg(&mut cmd, &mut recorded, "--git-dir");
                    push_arg(&mut cmd, &mut recorded, project.join(".git"));
                }
            }
            if call.work_tree {
                if let Some(project) = project {
                    push_arg(&mut cmd, &mut recorded, "--work-tree");
                    push_arg(&mut cmd, &mut recorded, project);
                }
            }
        }
        if call.literal {
            push_arg(&mut cmd, &mut recorded, "--literal-pathspecs");
        }
        for (key, value) in fixed_config()
            .into_iter()
            .chain(call.config.iter().cloned())
        {
            push_arg(&mut cmd, &mut recorded, "-c");
            push_arg(&mut cmd, &mut recorded, format!("{key}={value}"));
        }
        for arg in &call.args {
            cmd.arg(arg);
            recorded.push(arg.to_string_lossy().into_owned());
        }

        let mut child = cmd
            .spawn()
            .map_err(|err| AppError::Message(err.to_string()))?;
        let job = make_job().ok();
        if let Some(job) = &job {
            let process = HANDLE(child.as_raw_handle());
            let _ = unsafe { AssignProcessToJobObject(job.0, process) };
        }
        let mut stdout_pipe = child.stdout.take();
        let mut stderr_pipe = child.stderr.take();
        let stdout_thread = std::thread::spawn(move || read_all(stdout_pipe.as_mut()));
        let stderr_thread = std::thread::spawn(move || read_all(stderr_pipe.as_mut()));
        if !call.stdin.is_empty() {
            if let Some(mut pipe) = child.stdin.take() {
                use std::io::Write;
                let _ = pipe.write_all(&call.stdin);
            }
        }
        let started = Instant::now();
        let status = loop {
            if call
                .cancel
                .as_ref()
                .is_some_and(|flag| flag.load(Ordering::SeqCst))
            {
                if let Some(job) = &job {
                    let _ = unsafe { TerminateJobObject(job.0, 1) };
                }
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_thread.join();
                let _ = stderr_thread.join();
                return Err(AppError::Cancelled);
            }
            if call
                .timeout
                .is_some_and(|limit| started.elapsed() >= limit)
            {
                if let Some(job) = &job {
                    let _ = unsafe { TerminateJobObject(job.0, 1) };
                }
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_thread.join();
                let _ = stderr_thread.join();
                return Err(AppError::Cancelled);
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(err) => {
                    let _ = stdout_thread.join();
                    let _ = stderr_thread.join();
                    return Err(AppError::Message(err.to_string()));
                }
            }
        };
        drop(job);
        let stdout = stdout_thread.join().unwrap_or_default();
        let stderr = stderr_thread.join().unwrap_or_default();
        let code = status.code().unwrap_or(-1);
        Ok((
            GitOutput {
                code,
                stdout,
                stderr,
            },
            recorded,
        ))
    }

    fn apply_env(&self, cmd: &mut Command) {
        for (key, _) in std::env::vars() {
            if key.starts_with("GIT_") || key.starts_with("GCM_") {
                cmd.env_remove(key);
            }
        }
        let git_cmd = self.exe.parent().unwrap_or(Path::new("."));
        let root = self.exe.parent().and_then(|parent| parent.parent());
        let inherited = std::env::var_os("PATH").unwrap_or_default();
        let mut path = OsString::new();
        path.push(git_cmd);
        if let Some(root) = root {
            for name in ["mingw64", "ucrt64"] {
                let bin = root.join(name).join("bin");
                if bin.is_dir() {
                    path.push(";");
                    path.push(bin);
                }
            }
        }
        if !inherited.is_empty() {
            path.push(";");
            path.push(&inherited);
        }
        let temp = self.temp.to_string_lossy().to_string();
        cmd.env("PATH", &path)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", &self.global_config)
            .env("GIT_TEMPLATE_DIR", &self.template)
            .env("TEMP", &temp)
            .env("TMP", &temp)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GCM_INTERACTIVE", "never")
            .env("LC_ALL", "C.UTF-8");
    }

    fn write_log(&self, call: &GitCall, args: &[String], output: &GitOutput) {
        let ok = call.ok_codes.contains(&output.code);
        match call.log {
            LogMode::Silent => return,
            LogMode::OnError if ok => return,
            LogMode::Always | LogMode::OnError => {}
        }
        let command = args.join(" ");
        let mut line = format!("{}\t{}\t{}", call.label, command, output.code);
        if !ok {
            if let Some(err) = output
                .stderr_text()
                .lines()
                .find(|line| !line.trim().is_empty())
            {
                line.push('\t');
                line.push_str(err.trim());
            }
        }
        self.log.line(&line);
    }
}

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct Job(HANDLE);

impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn make_job() -> Result<Job, AppError> {
    let handle = unsafe {
        CreateJobObjectW(None, PCWSTR::null()).map_err(|err| AppError::Message(err.to_string()))?
    };
    Ok(Job(handle))
}

fn index_lock(stderr: &str) -> bool {
    stderr.to_lowercase().contains("index.lock")
}

fn fixed_config() -> Vec<(String, String)> {
    [
        ("core.quotepath", "false"),
        ("core.longpaths", "true"),
        ("core.autocrlf", "false"),
        ("i18n.commitEncoding", "utf-8"),
        ("i18n.logOutputEncoding", "utf-8"),
        ("init.defaultBranch", "main"),
        ("advice.detachedHead", "false"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

fn push_arg(cmd: &mut Command, recorded: &mut Vec<String>, arg: impl AsRef<std::ffi::OsStr>) {
    let value = arg.as_ref().to_string_lossy().into_owned();
    recorded.push(value);
    cmd.arg(arg);
}

fn read_all(pipe: Option<&mut impl Read>) -> Vec<u8> {
    let mut buf = Vec::new();
    if let Some(pipe) = pipe {
        let _ = pipe.read_to_end(&mut buf);
    }
    buf
}
