use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_FLAGS_AND_ATTRIBUTES, GetFileAttributesW, INVALID_FILE_ATTRIBUTES,
    SetFileAttributesW,
};
use windows::core::PCWSTR;

use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitCall, GitRunner, LogMode};
use crate::util::{self, same_rel};

const EXCLUDE_LINE: &str = "/.gitonlan/";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectConfig {
    #[serde(default)]
    pub shares: Vec<String>,
    #[serde(default, rename = "localOnly")]
    pub local_only: Vec<String>,
}

impl Default for ProjectConfig {
    fn default() -> Self {
        Self {
            shares: Vec::new(),
            local_only: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderKind {
    NoGit,
    InsideRepo { root: PathBuf },
    GitFile,
    NoCommit,
    HasCommit,
}

pub fn load(project: &Path) -> ProjectConfig {
    let path = project.join(".gitonlan").join("config.json");
    let Ok(bytes) = fs::read(path) else {
        return ProjectConfig::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

pub fn save(project: &Path, config: &ProjectConfig) -> Result<(), AppError> {
    let dir = project.join(".gitonlan");
    fs::create_dir_all(&dir)?;
    hide_dir(&dir);
    let dest = dir.join("config.json");
    let tmp = dir.join("config.json.tmp");
    let bytes =
        serde_json::to_vec_pretty(config).map_err(|err| AppError::Message(err.to_string()))?;
    util::atomic_write(&dest, &tmp, &bytes).map_err(|_| AppError::DataNotWritable)
}

pub fn classify(git: &GitRunner, path: &Path) -> Result<FolderKind, AppError> {
    if !path.is_dir() {
        return Err(AppError::Message("project".into()));
    }
    let dot = path.join(".git");
    if dot.is_file() {
        return Ok(FolderKind::GitFile);
    }
    if !dot.is_dir() {
        return Ok(match git.show_toplevel(path)? {
            Some(root) if !same_dir(&root, path) => FolderKind::InsideRepo { root },
            _ => FolderKind::NoGit,
        });
    }
    let previous = git.project();
    git.set_project(Some(path.to_path_buf()));
    let has_commit = git::has_commit(git);
    git.set_project(previous);
    if has_commit {
        Ok(FolderKind::HasCommit)
    } else {
        Ok(FolderKind::NoCommit)
    }
}

pub fn bind(ctx: &Ctx, path: &Path) -> Result<FolderKind, AppError> {
    let kind = classify(&ctx.git, path)?;
    if matches!(kind, FolderKind::GitFile | FolderKind::InsideRepo { .. }) {
        return Ok(kind);
    }
    crate::services::settings::remember_project(ctx, path);
    ctx.git.set_project(Some(path.to_path_buf()));
    let config = load(path);
    *ctx.project.lock().unwrap_or_else(|err| err.into_inner()) = config;
    if path.join(".git").is_dir() {
        ensure_exclude(path)?;
        // Lỗi ở đây không chặn việc mở thư mục: lần mở sau thử lại.
        let _ = git::settle_revert(&ctx.git);
    }
    Ok(kind)
}

pub fn ensure_repo(ctx: &Ctx) -> Result<(), AppError> {
    let project = ctx
        .project_path()
        .ok_or(AppError::Message("project".into()))?;
    let dot = project.join(".git");
    if dot.is_file() {
        return Err(AppError::GitFile);
    }
    if !dot.is_dir() {
        if let Some(root) = ctx.git.show_toplevel(&project)? {
            if !same_dir(&root, &project) {
                return Err(AppError::Nested(root.to_string_lossy().to_string()));
            }
        }
        let path = project.to_string_lossy().to_string();
        let init = ctx.git.run(
            GitCall::new(["init", &path])
                .repo(false)
                .worktree(false)
                .log(LogMode::Always),
        )?;
        if init.code != 0 {
            return Err(git::classify("", &init));
        }
    }
    ctx.git.set_project(Some(project.clone()));
    if !git::repo_info(&ctx.git).has_commit {
        let pointed = ctx.git.run(
            GitCall::new(["symbolic-ref", "HEAD", "refs/heads/main"])
                .worktree(false)
                .log(LogMode::Always),
        )?;
        if pointed.code != 0 {
            return Err(git::classify("", &pointed));
        }
    }
    ensure_exclude(&project)
}

pub fn ensure_exclude(project: &Path) -> Result<(), AppError> {
    let path = project.join(".git").join("info").join("exclude");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let current = fs::read_to_string(&path).unwrap_or_default();
    if current.lines().any(|line| line.trim() == EXCLUDE_LINE) {
        return Ok(());
    }
    let mut next = current;
    if !next.is_empty() && !next.ends_with('\n') {
        next.push('\n');
    }
    next.push_str(EXCLUDE_LINE);
    next.push('\n');
    fs::write(path, next)?;
    Ok(())
}

pub fn add_share(ctx: &Ctx, raw: &str) -> bool {
    let raw = util::share_folder(raw);
    if raw.is_empty() || ctx.project_path().is_none() {
        return false;
    }
    let id = util::share_id(&raw);
    let mut added = false;
    let _ = ctx.update_config(|slot| {
        if slot.shares.iter().any(|share| util::share_id(share) == id) {
            return;
        }
        slot.shares.push(raw.to_string());
        added = true;
    });
    added
}

pub fn remove_share(ctx: &Ctx, raw: &str) {
    let id = util::share_id(raw);
    let _ = ctx.update_config(|slot| slot.shares.retain(|share| util::share_id(share) != id));
}

pub fn set_local_only(ctx: &Ctx, path: &str, on: bool) {
    let rel = util::rel_slash(path);
    let _ = ctx.update_config(|slot| {
        slot.local_only.retain(|item| !same_rel(item, &rel));
        if on {
            slot.local_only.push(rel);
        }
    });
}

pub fn is_local_only(list: &[String], path: &str) -> bool {
    list.iter().any(|item| same_rel(item, path))
}

pub fn rename_to_main(ctx: &Ctx) -> Result<(), AppError> {
    git::require_writable(&ctx.git)?;
    let name = git::branch_name(&ctx.git);
    if name.is_empty() {
        return Err(AppError::NotOnMain);
    }
    if name == "main" {
        return Ok(());
    }
    let output = ctx.git.run(
        GitCall::new(["branch", "-m", &name, "main"])
            .worktree(false)
            .log(LogMode::Always),
    )?;
    if output.code != 0 {
        Err(git::classify("", &output))
    } else {
        Ok(())
    }
}

pub fn same_dir(left: &Path, right: &Path) -> bool {
    folder_key(&left.to_string_lossy()) == folder_key(&right.to_string_lossy())
}

fn folder_key(value: &str) -> String {
    value
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

fn hide_dir(path: &Path) {
    let wide = util::wide_path(path);
    unsafe {
        let attrs = GetFileAttributesW(PCWSTR(wide.as_ptr()));
        if attrs == INVALID_FILE_ATTRIBUTES {
            return;
        }
        let _ = SetFileAttributesW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(attrs | FILE_ATTRIBUTE_HIDDEN.0),
        );
    }
}
