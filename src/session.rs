use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter};

use crate::ctx::Ctx;
use crate::model::{ConflictKind, LockAction, LockInfo, Side};
use crate::services::attach::AttachSession;
use crate::services::conflict::ConflictFile;
use crate::services::overwrite::OverwritePlan;
use crate::services::project::{self, FolderKind};
use crate::services::pull::PullPreview;
use crate::services::share_watch::Watch;

#[derive(Clone)]
pub struct Session {
    pub ctx: Arc<Ctx>,
    pub gate: Gate,
    pub slots: Arc<Slots>,
}

pub struct Slots {
    pub missing: AtomicBool,
    pub prompt: Mutex<Prompt>,
    pub watch: Mutex<Option<Watch>>,
    pub watch_gen: AtomicU64,
    pub outcomes: Mutex<Vec<(String, crate::model::ShareOutcome)>>,
    pub attach: Mutex<Option<AttachSession>>,
    pub preview: Mutex<Option<PullPreview>>,
    pub overwrite: Mutex<Option<OverwritePlan>>,
    pub lock_clock: Mutex<LockClock>,
}

pub enum Prompt {
    None,
    GitFile,
    Nested(PathBuf),
}

pub struct LockClock {
    pub share: String,
    pub previous: String,
    pub since: Instant,
}

impl Session {
    pub fn open(ctx: Arc<Ctx>) -> Self {
        let (missing, prompt) = open_saved(&ctx);
        Self {
            ctx,
            gate: Gate::new(),
            slots: Arc::new(Slots {
                missing: AtomicBool::new(missing),
                prompt: Mutex::new(prompt),
                watch: Mutex::new(None),
                watch_gen: AtomicU64::new(0),
                outcomes: Mutex::new(Vec::new()),
                attach: Mutex::new(None),
                preview: Mutex::new(None),
                overwrite: Mutex::new(None),
                lock_clock: Mutex::new(LockClock {
                    share: String::new(),
                    previous: String::new(),
                    since: Instant::now(),
                }),
            }),
        }
    }
}

fn open_saved(ctx: &Ctx) -> (bool, Prompt) {
    let path = ctx.read_settings().project_path;
    if path.is_empty() {
        return (false, Prompt::None);
    }
    let path = PathBuf::from(path);
    if !path.is_dir() {
        return (true, Prompt::None);
    }
    match project::classify(&ctx.git, &path) {
        Ok(FolderKind::GitFile) => (false, Prompt::GitFile),
        Ok(FolderKind::InsideRepo { root }) => (false, Prompt::Nested(root)),
        Ok(_) => {
            let _ = project::bind(ctx, &path);
            // Lần ghép dở được nối lại ở commands::try_resume_attach sau khi Session sẵn sàng.
            (false, Prompt::None)
        }
        Err(_) => (false, Prompt::None),
    }
}

pub fn clear_cache(session: &Session) {
    *lock(&session.slots.watch) = None;
    lock(&session.slots.outcomes).clear();
    *lock(&session.slots.preview) = None;
    *lock(&session.slots.overwrite) = None;
}

pub fn take_attach(session: &Session) -> Option<AttachSession> {
    lock(&session.slots.attach).take()
}

fn lock<T>(slot: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    slot.lock().unwrap_or_else(|err| err.into_inner())
}

#[derive(Clone)]
pub struct Gate {
    inner: Arc<GateInner>,
}

struct GateInner {
    next: std::sync::atomic::AtomicU64,
    pending: Mutex<std::collections::HashMap<u64, Waiter>>,
}

enum Waiter {
    Lock(Sender<LockAction>),
    Conflict(Sender<Option<Vec<(String, Side)>>>),
}

#[derive(Clone, serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum GateEvent {
    Lock {
        id: u64,
        share: String,
        machine: String,
        user: String,
        started: String,
    },
    Conflict {
        id: u64,
        conflict: String,
        files: Vec<ConflictNote>,
    },
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictNote {
    pub path: String,
    pub binary: bool,
    pub group: Option<String>,
}

impl Gate {
    fn new() -> Self {
        Self {
            inner: Arc::new(GateInner {
                next: std::sync::atomic::AtomicU64::new(1),
                pending: Mutex::new(std::collections::HashMap::new()),
            }),
        }
    }

    pub fn ask_lock(&self, app: &AppHandle, share: &str, info: &LockInfo) -> LockAction {
        let id = self.inner.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        lock(&self.inner.pending).insert(id, Waiter::Lock(tx));
        let _ = app.emit(
            "gate",
            GateEvent::Lock {
                id,
                share: share.to_string(),
                machine: info.machine.clone(),
                user: info.user.clone(),
                started: info.started.clone(),
            },
        );
        rx.recv_timeout(Duration::from_secs(30 * 60))
            .unwrap_or(LockAction::Skip)
    }

    pub fn ask_conflict(
        &self,
        app: &AppHandle,
        kind: ConflictKind,
        files: &[ConflictFile],
    ) -> Option<Vec<(String, Side)>> {
        let id = self.inner.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        lock(&self.inner.pending).insert(id, Waiter::Conflict(tx));
        let _ = app.emit(
            "gate",
            GateEvent::Conflict {
                id,
                conflict: conflict_name(kind).to_string(),
                files: files
                    .iter()
                    .map(|file| ConflictNote {
                        path: file.path.clone(),
                        binary: file.binary,
                        group: file.group.clone(),
                    })
                    .collect(),
            },
        );
        rx.recv_timeout(Duration::from_secs(30 * 60)).ok().flatten()
    }

    pub fn reply_lock(&self, id: u64, action: LockAction) -> bool {
        let Some(Waiter::Lock(tx)) = lock(&self.inner.pending).remove(&id) else {
            return false;
        };
        tx.send(action).is_ok()
    }

    pub fn reply_conflict(&self, id: u64, choices: Option<Vec<(String, Side)>>) -> bool {
        let Some(Waiter::Conflict(tx)) = lock(&self.inner.pending).remove(&id) else {
            return false;
        };
        tx.send(choices).is_ok()
    }
}

pub fn conflict_name(kind: ConflictKind) -> &'static str {
    match kind {
        ConflictKind::Merge => "merge",
        ConflictKind::Revert => "revert",
        ConflictKind::StashPop => "stash",
    }
}

pub fn conflict_kind(name: &str) -> ConflictKind {
    match name {
        "revert" => ConflictKind::Revert,
        "stash" => ConflictKind::StashPop,
        _ => ConflictKind::Merge,
    }
}
