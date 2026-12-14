use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard};

use tauri::{AppHandle, Emitter, State};

use crate::error::AppError;
use crate::git::{self, LogCommit};
use crate::l10n::Strings;
use crate::model::{
    CommitKind, DiffLine, DiffText, FileStatus, IGNORE_PATTERNS, LockAction, LockInfo, Presence,
    Relation, ShareOutcome, Side,
};
use crate::services::attach::AttachSession;
use crate::services::history::HistoryRow;
use crate::services::pull::{PullPreview, PullSource};
use crate::services::share_watch::ShareSnapshot;
use crate::services::{
    app_update, attach, branch, commit, conflict, first_commit, history, overwrite, project, pull,
    push, settings, share_lock, share_probe, share_sync, working_files,
};
use crate::session::{self, Session, conflict_kind};
use crate::util::{self, share_host, share_ref};
use crate::{Ctx, shell};

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CmdError {
    pub key: Option<String>,
    pub args: Vec<String>,
    pub detail: Option<String>,
}

impl CmdError {
    fn key(key: &str, args: &[&str]) -> Self {
        Self {
            key: Some(key.to_string()),
            args: args.iter().map(|item| (*item).to_string()).collect(),
            detail: None,
        }
    }

    fn text(detail: &str) -> Self {
        Self {
            key: None,
            args: Vec::new(),
            detail: Some(detail.to_string()),
        }
    }
}

impl From<AppError> for CmdError {
    fn from(err: AppError) -> Self {
        let detail = err.detail().map(str::to_string);
        let (key, args) = match err.known_key() {
            Some((key, args)) => (
                Some(key.to_string()),
                args.into_iter().map(str::to_string).collect(),
            ),
            None => (None, Vec::new()),
        };
        Self { key, args, detail }
    }
}

impl std::fmt::Display for CmdError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (&self.key, &self.detail) {
            (_, Some(detail)) => write!(f, "{detail}"),
            (Some(key), _) => write!(f, "{key}"),
            _ => write!(f, "error"),
        }
    }
}

impl std::error::Error for CmdError {}

#[derive(Clone, serde::Serialize)]
pub struct Progress {
    phase: String,
    share: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    strings: HashMap<String, String>,
    language: String,
    authors: Vec<String>,
    author: String,
    project_path: String,
    project_name: String,
    recent: Vec<String>,
    missing: bool,
    git_present: bool,
    bound: bool,
    shares: Vec<String>,
    repo: RepoView,
    files: Vec<FileView>,
    rows: Vec<ShareRowView>,
    incoming: Option<u32>,
    outgoing: Option<u32>,
    incoming_author: String,
    watch_when: String,
    reached_any: bool,
    probed: bool,
    outcomes: Vec<OutcomeView>,
    ignore: Vec<String>,
    ignore_present: Vec<String>,
    pending_attach: bool,
    attach_share: String,
    attach_backup: String,
    version: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoView {
    has_commit: bool,
    branch: String,
    missing_main: bool,
    detached: bool,
    foreign: bool,
    conflict: String,
    conflict_count: usize,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileView {
    path: String,
    status: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareRowView {
    url: String,
    host: String,
    reachable: bool,
    presence: String,
    relation: String,
    older_than: String,
    lock_machine: String,
    lock_user: String,
    lock_started: String,
    summary: String,
    author: String,
    when: String,
    oid: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutcomeView {
    url: String,
    host: String,
    kind: String,
    machine: String,
    detail: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenView {
    kind: String,
    root: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendView {
    branch: String,
    pushed: bool,
    committed: bool,
    need_pull: bool,
    outcomes: Vec<OutcomeView>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PushView {
    need_pull: bool,
    outcomes: Vec<OutcomeView>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullResult {
    paused: bool,
    need_pull: bool,
    outcomes: Vec<OutcomeView>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryView {
    oid: String,
    subject: String,
    title: String,
    author: String,
    when: String,
    shares: String,
    message: String,
    branches: Vec<String>,
    merge: bool,
    meta: String,
    detail: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffView {
    binary: bool,
    text: String,
    hidden: usize,
    lines: Vec<DiffLine>,
    missing: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchView {
    name: String,
    current: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitView {
    subject: String,
    author: String,
    when: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewFileView {
    path: String,
    status: String,
    will_conflict: bool,
    dirty: bool,
    move_aside: bool,
    committed: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullSourceView {
    url: String,
    host: String,
    suggested: bool,
    summary: String,
    author: String,
    when: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewView {
    share: String,
    host: String,
    oid: String,
    commits: Vec<CommitView>,
    files: Vec<PreviewFileView>,
    unpushed: u32,
    dirty: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachFileView {
    path: String,
    group: String,
    take: bool,
    binary: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachView {
    share: String,
    host: String,
    backup: String,
    resumed: bool,
    files: Vec<AttachFileView>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverwriteView {
    share: String,
    host: String,
    oid: String,
    commits: Vec<CommitView>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LockStatus {
    held: bool,
    signal: String,
    seconds: u64,
    machine: String,
    user: String,
    started: String,
}

#[derive(serde::Deserialize)]
pub struct ChoiceIn {
    path: String,
    side: String,
}

#[derive(serde::Deserialize)]
pub struct GateReply {
    id: u64,
    #[serde(default)]
    lock: Option<String>,
    #[serde(default)]
    cancel: bool,
    #[serde(default)]
    choices: Vec<ChoiceIn>,
}

struct Busy<'a>(&'a Ctx);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.busy.store(false, Ordering::SeqCst);
    }
}

fn mark_busy(ctx: &Ctx) -> Busy<'_> {
    ctx.cancel.store(false, Ordering::SeqCst);
    ctx.busy.store(true, Ordering::SeqCst);
    Busy(ctx)
}

#[tauri::command]
pub fn cancel_work(session: State<'_, Session>) {
    session.ctx.cancel.store(true, Ordering::SeqCst);
}

async fn block<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, CmdError> + Send + 'static,
) -> Result<T, CmdError> {
    match tauri::async_runtime::spawn_blocking(job).await {
        Ok(result) => result,
        Err(err) => Err(CmdError::text(&err.to_string())),
    }
}

fn guard<T>(slot: &Mutex<T>) -> MutexGuard<'_, T> {
    slot.lock().unwrap_or_else(|err| err.into_inner())
}

fn store_watch(session: &Session) {
    if session.ctx.git.project().is_none() || !git::repo_info(&session.ctx.git).has_commit {
        return;
    }
    if let Ok(watch) = share_sync::recall(&session.ctx) {
        *guard(&session.slots.watch) = Some(watch);
        session.slots.watch_gen.fetch_add(1, Ordering::SeqCst);
    }
}

fn emit_committed(app: &AppHandle) {
    let _ = app.emit("committed", true);
}

fn emit_progress(app: &AppHandle, share: &str) {
    let _ = app.emit(
        "progress",
        Progress {
            phase: "push".into(),
            share: share.to_string(),
        },
    );
}

#[tauri::command]
pub async fn resume_attach(session: State<'_, Session>) -> Result<Option<AttachView>, CmdError> {
    let session = session.inner().clone();
    block(move || {
        if let Some(current) = guard(&session.slots.attach).clone() {
            if current.resumed {
                return Ok(Some(attach_view(&current)));
            }
        }
        try_resume_attach(&session);
        Ok(guard(&session.slots.attach)
            .clone()
            .filter(|item| item.resumed)
            .map(|item| attach_view(&item)))
    })
    .await
}

#[tauri::command]
pub async fn check_app_update() -> bool {
    tauri::async_runtime::spawn_blocking(app_update::newer_release)
        .await
        .unwrap_or(false)
}

#[tauri::command]
pub fn open_app_release() {
    shell::open_url(app_update::RELEASE_PAGE);
}

#[tauri::command]
pub async fn snapshot(session: State<'_, Session>) -> Result<Snapshot, CmdError> {
    let session = session.inner().clone();
    block(move || build_snapshot(&session)).await
}

#[tauri::command]
pub fn set_language(session: State<'_, Session>, code: String) -> HashMap<String, String> {
    let lang = crate::model::Language::parse(&code);
    settings::set_language(&session.ctx, lang);
    Strings::load(lang).entries().clone()
}

#[tauri::command]
pub fn set_author(session: State<'_, Session>, name: String) {
    settings::set_author(&session.ctx, name.trim());
}

#[tauri::command]
pub fn remove_author(session: State<'_, Session>, name: String) {
    settings::remove_author(&session.ctx, name.trim());
}

#[tauri::command]
pub fn pick_folder() -> String {
    shell::pick_folder()
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_default()
}

#[tauri::command]
pub fn pick_share(title: String) -> String {
    shell::pick_share(&title)
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_default()
}

#[tauri::command]
pub async fn open_project(session: State<'_, Session>, path: String) -> Result<OpenView, CmdError> {
    let session = session.inner().clone();
    block(move || open_project_at(&session, &path)).await
}

#[tauri::command]
pub async fn rename_main(session: State<'_, Session>) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        project::rename_to_main(&session.ctx)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn work_diff(
    session: State<'_, Session>,
    path: String,
    status: String,
) -> Result<DiffView, CmdError> {
    let session = session.inner().clone();
    block(move || {
        Ok(diff_view(&working_files::diff_work(
            &session.ctx,
            &path,
            status_of(&status),
        )?))
    })
    .await
}

#[tauri::command]
pub async fn project_children(
    session: State<'_, Session>,
    path: String,
) -> Result<Vec<working_files::ProjectNode>, CmdError> {
    let session = session.inner().clone();
    block(move || Ok(working_files::list_children(&session.ctx, &path)?)).await
}

#[tauri::command]
pub async fn project_search(
    session: State<'_, Session>,
    query: String,
) -> Result<working_files::ProjectLookup, CmdError> {
    let session = session.inner().clone();
    block(move || Ok(working_files::search_project(&session.ctx, &query)?)).await
}

#[tauri::command]
pub async fn ignored_rules(
    session: State<'_, Session>,
) -> Result<Vec<working_files::ProjectNode>, CmdError> {
    let session = session.inner().clone();
    block(move || Ok(working_files::ignored_rules(&session.ctx)?)).await
}

#[tauri::command]
pub async fn stop_sending(session: State<'_, Session>, path: String) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        working_files::stop_sending(&session.ctx, &path)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn send_path_again(session: State<'_, Session>, path: String) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        working_files::send_path_again(&session.ctx, &path)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn stop_paths(session: State<'_, Session>, paths: Vec<String>) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        working_files::stop_paths(&session.ctx, &paths)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn restore_paths(
    session: State<'_, Session>,
    paths: Vec<String>,
) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        working_files::restore_paths(&session.ctx, &paths)?;
        Ok(())
    })
    .await
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkTextView {
    binary: bool,
    text: String,
}

#[tauri::command]
pub async fn read_work_file(
    session: State<'_, Session>,
    path: String,
) -> Result<WorkTextView, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let text = working_files::read_text(&session.ctx, &path)?;
        Ok(WorkTextView {
            binary: text.binary,
            text: text.text,
        })
    })
    .await
}

#[tauri::command]
pub async fn write_work_file(
    session: State<'_, Session>,
    path: String,
    text: String,
) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        working_files::write_text(&session.ctx, &path, &text)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn discard_hunk(
    session: State<'_, Session>,
    path: String,
    hunk: u32,
) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        working_files::discard_hunk(&session.ctx, &path, hunk)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn discard_file(session: State<'_, Session>, path: String) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        working_files::discard(&session.ctx, &path)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn discard_all(session: State<'_, Session>) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        working_files::discard_all(&session.ctx)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn preview_message(
    session: State<'_, Session>,
    kind: String,
    summary: String,
    part: String,
    changed: String,
    reason: String,
) -> String {
    commit::preview_message(
        &session.ctx,
        kind_of(&kind),
        &summary,
        &part,
        &changed,
        &reason,
    )
}

#[tauri::command]
pub async fn send_commit(
    app: AppHandle,
    session: State<'_, Session>,
    kind: String,
    summary: String,
    part: String,
    changed: String,
    reason: String,
) -> Result<SendView, CmdError> {
    let session = session.inner().clone();
    block(move || send_now(&app, &session, &kind, &summary, &part, &changed, &reason)).await
}

#[tauri::command]
pub async fn push_shares(
    app: AppHandle,
    session: State<'_, Session>,
    urls: Vec<String>,
) -> Result<PushView, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        let choice = |share: &str, info: &LockInfo| session.gate.ask_lock(&app, share, info);
        let report = push::push_listed(&session.ctx, &urls, &choice)?;
        store_watch(&session);
        Ok(push_view(&session, &report.items))
    })
    .await
}

#[tauri::command]
pub async fn share_history(
    session: State<'_, Session>,
    url: String,
) -> Result<Vec<HistoryView>, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        if !session
            .ctx
            .read_config()
            .shares
            .iter()
            .any(|item| item == &url)
        {
            return Err(CmdError::text("share"));
        }
        push::fetch_share(&session.ctx, &url)?;
        let tips = history::share_tips(&session.ctx);
        let rows = history::list_range(&session.ctx, &share_ref(&url), &tips)?;
        Ok(rows.iter().map(history_view).collect())
    })
    .await
}

#[tauri::command]
pub async fn load_history(session: State<'_, Session>) -> Result<Vec<HistoryView>, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let tips = history::share_tips(&session.ctx);
        let rows = history::list(&session.ctx, &tips)?;
        Ok(rows.iter().map(history_view).collect())
    })
    .await
}

#[tauri::command]
pub async fn history_files(
    session: State<'_, Session>,
    oid: String,
) -> Result<Vec<FileView>, CmdError> {
    let session = session.inner().clone();
    block(move || {
        Ok(history::files(&session.ctx, &oid)?
            .into_iter()
            .map(file_view)
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn history_diff(
    session: State<'_, Session>,
    oid: String,
    path: String,
    status: String,
) -> Result<DiffView, CmdError> {
    let session = session.inner().clone();
    block(move || {
        Ok(diff_view(&history::diff(
            &session.ctx,
            &oid,
            &path,
            status_of(&status),
        )?))
    })
    .await
}

#[tauri::command]
pub async fn revert_commit(
    app: AppHandle,
    session: State<'_, Session>,
    oid: String,
) -> Result<String, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        let resolve = |kind, files: &[crate::services::conflict::ConflictFile]| {
            session.gate.ask_conflict(&app, kind, files)
        };
        Ok(history::start_revert(&session.ctx, &oid, &resolve)?)
    })
    .await
}

#[tauri::command]
pub async fn probe(session: State<'_, Session>) -> Result<Snapshot, CmdError> {
    let session = session.inner().clone();
    block(move || {
        if session.ctx.git.project().is_some() && git::repo_info(&session.ctx.git).has_commit {
            let seen = session.slots.watch_gen.load(Ordering::SeqCst);
            let watch = share_sync::inspect(&session.ctx)?;
            if session.slots.watch_gen.load(Ordering::SeqCst) == seen {
                *guard(&session.slots.watch) = Some(watch);
            }
        }
        build_snapshot(&session)
    })
    .await
}

#[tauri::command]
pub fn add_share(session: State<'_, Session>, url: String) -> bool {
    project::add_share(&session.ctx, &url)
}

#[tauri::command]
pub fn remove_share(session: State<'_, Session>, url: String) {
    project::remove_share(&session.ctx, &url);
}

#[tauri::command]
pub async fn preview_pull(
    session: State<'_, Session>,
    share: String,
) -> Result<Option<PreviewView>, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        let preview = if share.is_empty() {
            pull::preview_next(&session.ctx)?
        } else {
            Some(pull::preview_share(&session.ctx, &share)?)
        };
        let view = preview.as_ref().map(preview_view);
        *guard(&session.slots.preview) = preview;
        Ok(view)
    })
    .await
}

#[tauri::command]
pub async fn pull_sources(session: State<'_, Session>) -> Result<Vec<PullSourceView>, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        Ok(pull::sources(&session.ctx)?
            .into_iter()
            .map(source_view)
            .collect())
    })
    .await
}

fn source_view(source: PullSource) -> PullSourceView {
    PullSourceView {
        url: source.url,
        host: source.host,
        suggested: source.suggested,
        summary: source.summary,
        author: source.author,
        when: source.when,
    }
}

#[tauri::command]
pub async fn pull_diff(session: State<'_, Session>, path: String) -> Result<DiffView, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let Some(preview) = guard(&session.slots.preview).clone() else {
            return Err(CmdError::text("pull"));
        };
        Ok(diff_view(&pull::preview_diff(
            &session.ctx,
            &preview,
            &path,
        )?))
    })
    .await
}

#[tauri::command]
pub async fn apply_pull(
    app: AppHandle,
    session: State<'_, Session>,
) -> Result<PullResult, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        let Some(preview) = guard(&session.slots.preview).clone() else {
            return Err(CmdError::text("pull"));
        };
        let resolve = |kind, files: &[crate::services::conflict::ConflictFile]| {
            session.gate.ask_conflict(&app, kind, files)
        };
        let choice = |share: &str, info: &LockInfo| session.gate.ask_lock(&app, share, info);
        let outcome = pull::apply(&session.ctx, &preview, &resolve, &choice)?;
        if !outcome.paused {
            *guard(&session.slots.preview) = None;
        }
        let items = outcome.push.map(|push| push.items).unwrap_or_default();
        let view = push_view(&session, &items);
        Ok(PullResult {
            paused: outcome.paused,
            need_pull: view.need_pull,
            outcomes: view.outcomes,
        })
    })
    .await
}

#[tauri::command]
pub async fn prepare_attach(
    session: State<'_, Session>,
    share: String,
) -> Result<AttachView, CmdError> {
    let session = session.inner().clone();
    block(move || prepare_one(&session, &share)).await
}

#[tauri::command]
pub async fn attach_diff(session: State<'_, Session>, path: String) -> Result<DiffView, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let Some(current) = guard(&session.slots.attach).clone() else {
            return Err(CmdError::text("attach"));
        };
        Ok(diff_view(&attach::file_diff(
            &session.ctx,
            &current,
            &path,
        )?))
    })
    .await
}

#[tauri::command]
pub fn set_attach(
    session: State<'_, Session>,
    paths: Vec<String>,
    take: bool,
) -> Result<AttachView, CmdError> {
    let mut slot = guard(&session.slots.attach);
    let Some(current) = slot.as_mut() else {
        return Err(CmdError::text("attach"));
    };
    for file in &mut current.files {
        if paths.iter().any(|path| util::same_rel(path, &file.path)) {
            let allowed = match file.group {
                crate::model::AttachGroup::OnlyLocal => !take,
                crate::model::AttachGroup::OnlyShare => take,
                crate::model::AttachGroup::Both => true,
            };
            if allowed {
                file.take_share = take;
            }
        }
    }
    Ok(attach_view(current))
}

#[tauri::command]
pub async fn adopt_attach(session: State<'_, Session>) -> Result<bool, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        let Some(mut current) = guard(&session.slots.attach).clone() else {
            return Err(CmdError::text("attach"));
        };
        let done = attach::adopt_missing(&session.ctx, &mut current)?;
        if done {
            *guard(&session.slots.attach) = None;
        } else {
            *guard(&session.slots.attach) = Some(current);
        }
        Ok(done)
    })
    .await
}

#[tauri::command]
pub fn finish_attach(session: State<'_, Session>) {
    attach::complete(&session.ctx);
    let _ = session::take_attach(&session);
}

#[tauri::command]
pub async fn apply_attach(session: State<'_, Session>) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        let Some(current) = guard(&session.slots.attach).clone() else {
            return Err(CmdError::text("attach"));
        };
        attach::apply(&session.ctx, &current)?;
        session::take_attach(&session);
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn cancel_attach(session: State<'_, Session>) {
    if let Some(current) = session::take_attach(&session) {
        attach::cancel(&session.ctx, &current);
    }
}

#[tauri::command]
pub async fn seed_share(
    app: AppHandle,
    session: State<'_, Session>,
    share: String,
) -> Result<Vec<OutcomeView>, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        let choice = |name: &str, info: &LockInfo| session.gate.ask_lock(&app, name, info);
        let outcome = first_commit::seed_empty(&session.ctx, &share, &choice)?;
        store_watch(&session);
        let items = vec![(share, outcome)];
        Ok(push_view(&session, &items).outcomes)
    })
    .await
}

#[tauri::command]
pub async fn update_older(
    app: AppHandle,
    session: State<'_, Session>,
) -> Result<PushView, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        let choice = |share: &str, info: &LockInfo| session.gate.ask_lock(&app, share, info);
        let report = share_sync::update_older(&session.ctx, &choice)?;
        store_watch(&session);
        Ok(push_view(&session, &report.items))
    })
    .await
}

#[tauri::command]
pub async fn plan_overwrite(
    session: State<'_, Session>,
    share: String,
) -> Result<OverwriteView, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        let plan = overwrite::plan(&session.ctx, &share)?;
        let view = OverwriteView {
            host: share_host(&plan.share),
            share: plan.share.clone(),
            oid: plan.oid.clone(),
            commits: plan.commits.iter().map(commit_view).collect(),
        };
        *guard(&session.slots.overwrite) = Some(plan);
        Ok(view)
    })
    .await
}

#[tauri::command]
pub async fn run_overwrite(app: AppHandle, session: State<'_, Session>) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        let Some(plan) = guard(&session.slots.overwrite).clone() else {
            return Err(CmdError::text("overwrite"));
        };
        let choice = |share: &str, info: &LockInfo| session.gate.ask_lock(&app, share, info);
        overwrite::run(&session.ctx, &plan, &choice)?;
        *guard(&session.slots.overwrite) = None;
        store_watch(&session);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn load_branches(session: State<'_, Session>) -> Result<Vec<BranchView>, CmdError> {
    let session = session.inner().clone();
    block(move || {
        Ok(branch::list(&session.ctx)?
            .into_iter()
            .map(|item| BranchView {
                name: item.name,
                current: item.current,
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn create_branch(session: State<'_, Session>, name: String) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        branch::create_and_switch(&session.ctx, &name)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn switch_branch(session: State<'_, Session>, name: String) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        branch::switch_to(&session.ctx, &name)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn merge_branch(
    app: AppHandle,
    session: State<'_, Session>,
    name: String,
) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        let resolve = |kind, files: &[crate::services::conflict::ConflictFile]| {
            session.gate.ask_conflict(&app, kind, files)
        };
        branch::merge_into_current(&session.ctx, &name, &resolve)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn gate_reply(session: State<'_, Session>, reply: GateReply) -> bool {
    if let Some(action) = reply.lock {
        return session.gate.reply_lock(reply.id, lock_action(&action));
    }
    if reply.cancel {
        return session.gate.reply_conflict(reply.id, None);
    }
    let choices = reply
        .choices
        .into_iter()
        .map(|item| (item.path, side_of(&item.side)))
        .collect();
    session.gate.reply_conflict(reply.id, Some(choices))
}

#[tauri::command]
pub fn lock_watch(session: State<'_, Session>, share: String) -> LockStatus {
    let info = share_lock::read(&share);
    let mut clock = guard(&session.slots.lock_clock);
    if clock.share != share {
        *clock = session::LockClock {
            share: share.clone(),
            previous: String::new(),
            since: std::time::Instant::now(),
        };
    }
    let Some(info) = info else {
        return LockStatus {
            held: false,
            signal: "gone".into(),
            seconds: 0,
            machine: String::new(),
            user: String::new(),
            started: String::new(),
        };
    };
    let elapsed = clock.since.elapsed();
    let signal_now = share_lock::signal_alive(&clock.previous, &info.heartbeat, elapsed);
    if clock.previous.is_empty() || clock.previous != info.heartbeat {
        clock.previous = info.heartbeat.clone();
        clock.since = std::time::Instant::now();
    }
    let signal = match signal_now {
        share_lock::Signal::Alive => "alive",
        share_lock::Signal::Stale => "stale",
        share_lock::Signal::Checking => "checking",
    };
    LockStatus {
        held: true,
        signal: signal.into(),
        seconds: elapsed.as_secs(),
        machine: info.machine,
        user: info.user,
        started: info.started,
    }
}

#[tauri::command]
pub fn break_lock(share: String) -> Result<(), CmdError> {
    share_lock::break_lock(&share).map_err(|_| CmdError::key("lock.still_held", &[]))
}

#[tauri::command]
pub async fn create_first(
    app: AppHandle,
    session: State<'_, Session>,
    patterns: Vec<String>,
) -> Result<Vec<OutcomeView>, CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        let progress = |share: &str| emit_progress(&app, share);
        let choice = |share: &str, info: &LockInfo| session.gate.ask_lock(&app, share, info);
        let report = first_commit::create_first(&session.ctx, &patterns, &progress, &choice)?;
        store_watch(&session);
        Ok(push_view(&session, &report.outcomes).outcomes)
    })
    .await
}

#[tauri::command]
pub async fn conflict_files(
    session: State<'_, Session>,
) -> Result<Vec<session::ConflictNote>, CmdError> {
    let session = session.inner().clone();
    block(move || {
        Ok(conflict::list_files(&session.ctx)?
            .into_iter()
            .map(|file| session::ConflictNote {
                path: file.path,
                binary: file.binary,
                group: file.group,
                stage2: file.stage2,
                stage3: file.stage3,
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn conflict_diff(
    session: State<'_, Session>,
    path: String,
    kind: String,
) -> Result<DiffView, CmdError> {
    let session = session.inner().clone();
    block(move || {
        Ok(diff_view(&conflict::file_diff(
            &session.ctx,
            &path,
            conflict_kind(&kind),
        )?))
    })
    .await
}

#[tauri::command]
pub async fn resolve_conflict(
    session: State<'_, Session>,
    kind: String,
    choices: Vec<ChoiceIn>,
) -> Result<(), CmdError> {
    let session = session.inner().clone();
    block(move || {
        let _busy = mark_busy(&session.ctx);
        let kind = conflict_kind(&kind);
        let parsed: Vec<(String, Side)> = choices
            .into_iter()
            .map(|item| (item.path, side_of(&item.side)))
            .collect();
        conflict::apply_choices(&session.ctx, &parsed, kind)?;
        if conflict::list_files(&session.ctx)?.is_empty() {
            conflict::finish(&session.ctx, kind, &session.ctx.author())?;
        }
        Ok(())
    })
    .await
}

fn open_project_at(session: &Session, path: &str) -> Result<OpenView, CmdError> {
    let path = PathBuf::from(path);
    if !path.is_dir() {
        return Ok(OpenView {
            kind: "missing".into(),
            root: String::new(),
        });
    }
    match project::classify(&session.ctx.git, &path)? {
        project::FolderKind::GitFile => Ok(OpenView {
            kind: "git-file".into(),
            root: String::new(),
        }),
        project::FolderKind::InsideRepo { root } => Ok(OpenView {
            kind: "nested".into(),
            root: root.to_string_lossy().to_string(),
        }),
        other => {
            if let Some(pending) = session::take_attach(session) {
                attach::cancel(&session.ctx, &pending);
            }
            session::clear_cache(session);
            project::bind(&session.ctx, &path)?;
            session
                .slots
                .missing
                .store(false, std::sync::atomic::Ordering::SeqCst);
            try_resume_attach(session);
            let kind = if matches!(other, project::FolderKind::HasCommit) {
                "ready"
            } else {
                "fresh"
            };
            Ok(OpenView {
                kind: kind.into(),
                root: String::new(),
            })
        }
    }
}

fn try_resume_attach(session: &Session) {
    let pending = guard(&session.slots.attach).is_some();
    if pending {
        return;
    }
    match attach::resume(&session.ctx) {
        Ok(Some(ready)) => *guard(&session.slots.attach) = Some(ready),
        Ok(None) => {}
        Err(err) => session.ctx.log.line(&format!("attach-resume: {err}")),
    }
}

fn prepare_one(session: &Session, share: &str) -> Result<AttachView, CmdError> {
    let _busy = mark_busy(&session.ctx);
    if let Some(old) = session::take_attach(session) {
        attach::cancel(&session.ctx, &old);
    }
    let ready = if share.is_empty() {
        prepare_welcome(&session.ctx)?
    } else {
        attach::prepare(&session.ctx, share)?
    };
    let view = attach_view(&ready);
    *guard(&session.slots.attach) = Some(ready);
    Ok(view)
}

fn prepare_welcome(ctx: &Ctx) -> Result<AttachSession, CmdError> {
    let shares = ctx.read_config().shares;
    if shares.is_empty() {
        return Err(AppError::NoShares.into());
    }
    let mut reached = false;
    for share in &shares {
        if !share_probe::can_reach(share) {
            continue;
        }
        reached = true;
        match attach::prepare(ctx, share) {
            Ok(ready) => return Ok(ready),
            Err(AppError::EmptyShare) => {}
            Err(err) => return Err(err.into()),
        }
    }
    if reached {
        Err(AppError::EmptyShare.into())
    } else {
        Err(CmdError::key("attach.no_share", &[]))
    }
}

fn settle_attach(session: &Session) {
    attach::complete(&session.ctx);
    let _ = session::take_attach(session);
}

fn send_now(
    app: &AppHandle,
    session: &Session,
    kind: &str,
    summary: &str,
    part: &str,
    changed: &str,
    reason: &str,
) -> Result<SendView, CmdError> {
    let _busy = mark_busy(&session.ctx);
    git::require_writable(&session.ctx.git)?;
    let repo = git::repo_info(&session.ctx.git);
    let kind = kind_of(kind);
    if repo.branch == "main" {
        let report = commit::send(&session.ctx, kind, summary, part, changed, reason, &|| {
            emit_committed(app)
        })?;
        let items = report.push.map(|push| push.items).unwrap_or_default();
        let view = push_view(session, &items);
        if report.committed {
            settle_attach(session);
        }
        return Ok(SendView {
            branch: report.branch,
            pushed: false,
            committed: report.committed,
            need_pull: view.need_pull,
            outcomes: view.outcomes,
        });
    }
    if session.ctx.author().trim().is_empty() {
        return Err(AppError::NoAuthor.into());
    }
    if summary.trim().is_empty() {
        return Err(AppError::NothingToCommit.into());
    }
    let message = commit::preview_message(&session.ctx, kind, summary, part, changed, reason);
    commit::commit_index(&session.ctx, &session.ctx.author(), &message)?;
    emit_committed(app);
    settle_attach(session);
    Ok(SendView {
        branch: repo.branch,
        pushed: false,
        committed: true,
        need_pull: false,
        outcomes: Vec::new(),
    })
}

fn build_snapshot(session: &Session) -> Result<Snapshot, CmdError> {
    let settings = session.ctx.read_settings();
    let lang = crate::model::Language::parse(&settings.language);
    let strings = Strings::load(lang);
    let repo_info = git::repo_info(&session.ctx.git);
    let files = if repo_info.has_commit {
        working_files::list(&session.ctx).unwrap_or_default()
    } else {
        Vec::new()
    };
    let hide = repo_info.missing_main;
    let watch = guard(&session.slots.watch);
    let (rows, incoming, outgoing, incoming_author, watch_when, reached_any, probed) =
        if let Some(watch) = watch.as_ref() {
            (
                watch.rows.iter().map(|row| row_view(row, hide)).collect(),
                if hide { None } else { watch.incoming },
                if hide { None } else { watch.outgoing },
                if hide {
                    String::new()
                } else {
                    watch.incoming_author.clone().unwrap_or_default()
                },
                util::format_local_time(&watch.when),
                watch.reached_any,
                true,
            )
        } else {
            (
                Vec::new(),
                None,
                None,
                String::new(),
                String::new(),
                false,
                false,
            )
        };
    drop(watch);
    let project_path = session
        .ctx
        .project_path()
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_else(|| settings.project_path.clone());
    let project_name = std::path::Path::new(&project_path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    // Một mutex không khoá lại được. Guard phải thả trước biểu thức sau, không để trong cùng một struct.
    let (pending_attach, attach_share, attach_backup) = {
        let slot = guard(&session.slots.attach);
        (
            slot.is_some(),
            slot.as_ref()
                .map(|item| item.share.clone())
                .unwrap_or_default(),
            slot.as_ref()
                .and_then(|item| item.backup.clone())
                .unwrap_or_default(),
        )
    };
    let outcomes = guard(&session.slots.outcomes)
        .iter()
        .map(|(url, outcome)| outcome_view(url, outcome))
        .collect();
    let bound = session.ctx.git.project().is_some();
    let ignore_present = session
        .ctx
        .project_path()
        .map(|path| first_commit::present_patterns(&path, IGNORE_PATTERNS))
        .unwrap_or_default();
    Ok(Snapshot {
        strings: strings.entries().clone(),
        language: lang.code().to_string(),
        authors: settings.authors,
        author: settings.last_author,
        project_name,
        recent: settings.recent_projects,
        missing: session
            .slots
            .missing
            .load(std::sync::atomic::Ordering::SeqCst),
        git_present: session.ctx.paths.git_present(),
        bound,
        shares: if bound {
            session.ctx.read_config().shares
        } else {
            Vec::new()
        },
        repo: RepoView {
            has_commit: repo_info.has_commit,
            branch: repo_info.branch,
            missing_main: repo_info.missing_main,
            detached: repo_info.detached,
            foreign: repo_info.foreign,
            conflict: repo_info
                .conflict
                .map(session::conflict_name)
                .unwrap_or("")
                .to_string(),
            conflict_count: repo_info.conflict_count,
        },
        files: files.into_iter().map(file_view).collect(),
        rows,
        incoming,
        outgoing,
        incoming_author,
        watch_when,
        reached_any,
        probed,
        outcomes,
        ignore: IGNORE_PATTERNS
            .iter()
            .map(|item| (*item).to_string())
            .collect(),
        ignore_present,
        pending_attach,
        attach_share,
        attach_backup,
        project_path,
        version: app_update::VERSION.to_string(),
    })
}

fn row_view(row: &ShareSnapshot, hide: bool) -> ShareRowView {
    ShareRowView {
        url: row.url.clone(),
        host: row.host.clone(),
        reachable: row.reachable,
        presence: presence_name(row.presence).to_string(),
        relation: if hide {
            String::new()
        } else {
            relation_name(row.relation).to_string()
        },
        older_than: if hide {
            String::new()
        } else {
            row.older_than.clone().unwrap_or_default()
        },
        lock_machine: row
            .lock
            .as_ref()
            .map(|info| info.machine.clone())
            .unwrap_or_default(),
        lock_user: row
            .lock
            .as_ref()
            .map(|info| info.user.clone())
            .unwrap_or_default(),
        lock_started: row
            .lock
            .as_ref()
            .map(|info| info.started.clone())
            .unwrap_or_default(),
        summary: row.summary.clone(),
        author: row.author.clone(),
        when: row.when.clone(),
        oid: row.oid.clone(),
    }
}

fn push_view(session: &Session, items: &[(String, ShareOutcome)]) -> PushView {
    let mut slot = guard(&session.slots.outcomes);
    for (url, outcome) in items {
        slot.retain(|(have, _)| have != url);
        slot.push((url.clone(), outcome.clone()));
    }
    PushView {
        need_pull: commit::outcomes_need_pull(items),
        outcomes: items
            .iter()
            .map(|(url, outcome)| outcome_view(url, outcome))
            .collect(),
    }
}

fn outcome_view(url: &str, outcome: &ShareOutcome) -> OutcomeView {
    let (kind, machine, detail) = match outcome {
        ShareOutcome::Pushed => ("pushed", String::new(), String::new()),
        ShareOutcome::Unreachable => ("unreachable", String::new(), String::new()),
        ShareOutcome::Newer => ("newer", String::new(), String::new()),
        ShareOutcome::Empty => ("empty", String::new(), String::new()),
        ShareOutcome::Missing => ("missing", String::new(), String::new()),
        ShareOutcome::Occupied => ("occupied", String::new(), String::new()),
        ShareOutcome::Unrelated => ("unrelated", String::new(), String::new()),
        ShareOutcome::Locked(info) => ("locked", info.machine.clone(), String::new()),
        ShareOutcome::Cancelled => ("cancelled", String::new(), String::new()),
        ShareOutcome::Failed(text) => ("failed", String::new(), text.clone()),
    };
    OutcomeView {
        url: url.to_string(),
        host: share_host(url),
        kind: kind.to_string(),
        machine,
        detail,
    }
}

fn file_view(file: crate::model::WorkFile) -> FileView {
    FileView {
        path: file.path,
        status: status_name(file.status).to_string(),
    }
}

fn history_view(row: &HistoryRow) -> HistoryView {
    HistoryView {
        title: row.title(),
        meta: history::list_meta(row),
        detail: history::detail_text(row),
        merge: row.is_merge(),
        oid: row.oid.clone(),
        subject: row.subject.clone(),
        author: row.author.clone(),
        when: row.when.clone(),
        shares: row.shares.clone(),
        message: row.message.clone(),
        branches: row.branches.clone(),
    }
}

fn diff_view(diff: &DiffText) -> DiffView {
    DiffView {
        binary: diff.binary,
        text: diff.text.clone(),
        hidden: diff.hidden_lines,
        lines: diff.lines.clone(),
        missing: diff.missing.clone(),
    }
}

fn preview_view(preview: &PullPreview) -> PreviewView {
    PreviewView {
        host: share_host(&preview.share),
        share: preview.share.clone(),
        oid: preview.oid.clone(),
        commits: preview.commits.iter().map(commit_view).collect(),
        files: preview
            .files
            .iter()
            .map(|file| PreviewFileView {
                path: file.path.clone(),
                status: status_name(file.status).to_string(),
                will_conflict: file.will_conflict,
                dirty: file.dirty,
                move_aside: file.move_aside,
                committed: file.committed_by_us,
            })
            .collect(),
        unpushed: preview.unpushed,
        dirty: preview.dirty,
    }
}

fn attach_view(session: &AttachSession) -> AttachView {
    AttachView {
        host: share_host(&session.share),
        share: session.share.clone(),
        backup: session.backup.clone().unwrap_or_default(),
        resumed: session.resumed,
        files: session
            .files
            .iter()
            .map(|file| AttachFileView {
                path: file.path.clone(),
                group: match file.group {
                    crate::model::AttachGroup::OnlyLocal => "local",
                    crate::model::AttachGroup::OnlyShare => "share",
                    crate::model::AttachGroup::Both => "both",
                }
                .to_string(),
                take: file.take_share,
                binary: file.binary,
            })
            .collect(),
    }
}

fn commit_view(commit: &LogCommit) -> CommitView {
    CommitView {
        subject: git::subject_of(&commit.message).to_string(),
        author: commit.author.clone(),
        when: util::format_local_time(&commit.when),
    }
}

fn relation_name(relation: Option<Relation>) -> &'static str {
    match relation {
        Some(Relation::Match) => "match",
        Some(Relation::ShareNewer) => "newer",
        Some(Relation::LocalNewer) => "local",
        Some(Relation::Diverged) => "diverged",
        Some(Relation::Empty) => "empty",
        Some(Relation::Unrelated) => "unrelated",
        Some(Relation::Occupied) => "occupied",
        None => "",
    }
}

fn presence_name(presence: Presence) -> &'static str {
    match presence {
        Presence::Reachable => "reachable",
        Presence::Unreachable => "unreachable",
        Presence::Missing => "missing",
        Presence::Denied => "denied",
        Presence::Failed => "failed",
    }
}

fn status_name(status: FileStatus) -> &'static str {
    match status {
        FileStatus::Added => "added",
        FileStatus::Modified => "modified",
        FileStatus::Deleted => "deleted",
    }
}

fn status_of(name: &str) -> FileStatus {
    match name {
        "added" => FileStatus::Added,
        "deleted" => FileStatus::Deleted,
        _ => FileStatus::Modified,
    }
}

fn kind_of(value: &str) -> CommitKind {
    match value {
        "fix" => CommitKind::Fix,
        "ui" => CommitKind::Ui,
        "other" => CommitKind::Other,
        _ => CommitKind::Feature,
    }
}

fn side_of(value: &str) -> Side {
    match value {
        "theirs" => Side::Theirs,
        "manual" => Side::Manual,
        _ => Side::Mine,
    }
}

fn lock_action(value: &str) -> LockAction {
    match value {
        "wait" => LockAction::Wait,
        "break" => LockAction::Break,
        _ => LockAction::Skip,
    }
}
