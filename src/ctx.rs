use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use crate::git::GitRunner;
use crate::log::Logger;
use crate::model::Language;
use crate::paths::AppPaths;
use crate::services::project::ProjectConfig;
use crate::services::settings::Settings;

pub struct Ctx {
    pub paths: AppPaths,
    pub settings: Mutex<Settings>,
    pub project: Mutex<ProjectConfig>,
    pub git: GitRunner,
    pub log: Logger,
    pub machine: String,
    pub busy: AtomicBool,
    /// Người dùng bấm Huỷ lúc đang đẩy / lấy về / đọc ổ.
    pub cancel: Arc<AtomicBool>,
}

impl Ctx {
    pub fn read_settings(&self) -> Settings {
        self.settings
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .clone()
    }

    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) {
        let mut guard = self.settings.lock().unwrap_or_else(|err| err.into_inner());
        f(&mut guard);
        let snapshot = guard.clone();
        drop(guard);
        if let Err(err) = crate::services::settings::save(&self.paths, &snapshot) {
            self.log.line(&format!("settings: {err}"));
        }
    }

    pub fn read_config(&self) -> ProjectConfig {
        self.project
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .clone()
    }

    pub fn update_config(&self, f: impl FnOnce(&mut ProjectConfig)) -> bool {
        let Some(path) = self.project_path() else {
            return false;
        };
        let mut guard = self.project.lock().unwrap_or_else(|err| err.into_inner());
        f(&mut guard);
        let snapshot = guard.clone();
        drop(guard);
        if let Err(err) = crate::services::project::save(&path, &snapshot) {
            self.log.line(&format!("project: {err}"));
        }
        true
    }

    pub fn language(&self) -> Language {
        Language::parse(&self.read_settings().language)
    }

    pub fn author(&self) -> String {
        self.read_settings().last_author
    }

    pub fn project_path(&self) -> Option<std::path::PathBuf> {
        let path = self.read_settings().project_path;
        let path = std::path::PathBuf::from(path);
        if path.is_dir() { Some(path) } else { None }
    }
}
