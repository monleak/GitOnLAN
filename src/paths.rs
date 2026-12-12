use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct AppPaths {
    pub root: PathBuf,
    pub git_exe: PathBuf,
    pub git_template: PathBuf,
    pub data: PathBuf,
    pub settings: PathBuf,
    pub gitconfig: PathBuf,
    pub aside: PathBuf,
    pub tmp: PathBuf,
    pub logs: PathBuf,
    pub log_file: PathBuf,
}

impl AppPaths {
    pub fn from_exe(exe: &Path) -> Self {
        let root = exe
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        Self::from_root(root)
    }

    pub fn from_root(root: PathBuf) -> Self {
        let data = root.join("data");
        Self {
            git_exe: root.join("git").join("cmd").join("git.exe"),
            git_template: root.join("git-template"),
            settings: data.join("settings.json"),
            gitconfig: data.join("gitonlan.gitconfig"),
            aside: data.join("bo-qua"),
            tmp: data.join("tmp"),
            logs: data.join("logs"),
            log_file: data.join("logs").join("gitonlan.log"),
            data,
            root,
        }
    }

    pub fn with_git_exe(mut self, git_exe: PathBuf) -> Self {
        self.git_exe = git_exe;
        self
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for dir in [
            &self.data,
            &self.aside,
            &self.tmp,
            &self.logs,
            &self.git_template,
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    pub fn git_present(&self) -> bool {
        self.git_exe.is_file()
    }
}
