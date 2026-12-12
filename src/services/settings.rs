use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::ctx::Ctx;
use crate::error::AppError;
use crate::model::Language;
use crate::paths::AppPaths;
use crate::util;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default, rename = "lastAuthor")]
    pub last_author: String,
    #[serde(default, rename = "projectPath")]
    pub project_path: String,
    #[serde(default, rename = "recentProjects")]
    pub recent_projects: Vec<String>,
    #[serde(default)]
    pub window: WindowSettings,
}

fn default_language() -> String {
    "vi".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WindowSettings {
    #[serde(default = "unset")]
    pub x: i32,
    #[serde(default = "unset")]
    pub y: i32,
    #[serde(default = "default_width")]
    pub width: i32,
    #[serde(default = "default_height")]
    pub height: i32,
    #[serde(default)]
    pub maximized: bool,
    #[serde(default = "default_split")]
    pub split: f64,
}

fn unset() -> i32 {
    i32::MIN
}
fn default_width() -> i32 {
    1100
}
fn default_height() -> i32 {
    720
}
fn default_split() -> f64 {
    0.33
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: util::default_language().code().into(),
            authors: Vec::new(),
            last_author: String::new(),
            project_path: String::new(),
            recent_projects: Vec::new(),
            window: WindowSettings::default(),
        }
    }
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            x: i32::MIN,
            y: i32::MIN,
            width: 1100,
            height: 720,
            maximized: false,
            split: 0.33,
        }
    }
}

pub fn load(paths: &AppPaths) -> Settings {
    let Ok(bytes) = std::fs::read(&paths.settings) else {
        let settings = Settings::default();
        let _ = save(paths, &settings);
        return settings;
    };
    serde_json::from_slice(&bytes).unwrap_or_else(|_| Settings::default())
}

pub fn save(paths: &AppPaths, settings: &Settings) -> Result<(), AppError> {
    let bytes =
        serde_json::to_vec_pretty(settings).map_err(|err| AppError::Message(err.to_string()))?;
    let tmp = paths.data.join("settings.json.tmp");
    util::atomic_write(&paths.settings, &tmp, &bytes).map_err(|_| AppError::DataNotWritable)
}

pub fn prune_recent(ctx: &Ctx) {
    ctx.update_settings(|slot| {
        slot.recent_projects.retain(|path| Path::new(path).is_dir());
    });
}

pub fn remember_project(ctx: &Ctx, path: &Path) {
    let text = path.to_string_lossy().to_string();
    ctx.update_settings(|slot| {
        slot.project_path = text.clone();
        slot.recent_projects
            .retain(|item| !same_folder(item, &text));
        slot.recent_projects.insert(0, text);
        slot.recent_projects.truncate(10);
    });
}

pub fn remember_author(settings: &mut Settings, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    settings.last_author = name.to_string();
    settings.authors.retain(|author| author != name);
    settings.authors.insert(0, name.to_string());
    settings.authors.truncate(10);
}

pub fn set_author(ctx: &Ctx, name: &str) {
    ctx.update_settings(|slot| remember_author(slot, name));
}

pub fn remove_author(ctx: &Ctx, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    ctx.update_settings(|slot| {
        slot.authors.retain(|author| author != name);
        if slot.last_author == name {
            slot.last_author = slot.authors.first().cloned().unwrap_or_default();
        }
    });
}

pub fn set_language(ctx: &Ctx, language: Language) {
    ctx.update_settings(|slot| slot.language = language.code().into());
}

pub fn set_window(ctx: &Ctx, window: WindowSettings) {
    ctx.update_settings(|slot| slot.window = window);
}

fn same_folder(left: &str, right: &str) -> bool {
    folder_key(left) == folder_key(right)
}

fn folder_key(value: &str) -> String {
    value
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}
