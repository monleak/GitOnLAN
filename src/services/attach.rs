use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitCall, LogMode, StatusEntry, classify};
use crate::model::{AttachGroup, FileStatus};
use crate::services::project;
use crate::services::push::fetch_share;
use crate::services::working_files;
use crate::util::{self, project_join, share_ref};

#[derive(Clone, Debug)]
pub struct AttachFile {
    pub path: String,
    pub group: AttachGroup,
    #[allow(dead_code)]
    pub status: FileStatus,
    pub take_share: bool,
    pub binary: bool,
}

#[derive(Clone, Debug)]
struct SavedMeta {
    name: String,
    aside: Option<PathBuf>,
    created: bool,
}

#[derive(Clone, Debug)]
pub struct AttachSession {
    pub share: String,
    pub files: Vec<AttachFile>,
    pub backup: Option<String>,
    /// Mở lại hộp sau khi app tắt giữa chừng.
    pub resumed: bool,
    pub checked_out: Vec<String>,
    saved: Vec<SavedMeta>,
    moved: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AttachMark {
    share: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    backup_branch: Option<String>,
    moved: String,
    #[serde(default)]
    had: Vec<String>,
    #[serde(default)]
    checked_out: Vec<String>,
}

pub fn prepare(ctx: &Ctx, share: &str) -> Result<AttachSession, AppError> {
    prepare_inner(ctx, share, None)
}

/// Mở lại lần ghép dở nếu `.gitonlan\attach.json` còn. Không còn việc dở thì `Ok(None)`.
pub fn resume(ctx: &Ctx) -> Result<Option<AttachSession>, AppError> {
    let Some(mark) = load_mark(ctx) else {
        return Ok(None);
    };
    let share = mark.share.clone();
    match prepare_inner(ctx, &share, Some(mark)) {
        Ok(session) => Ok(Some(session)),
        Err(AppError::EmptyShare) | Err(AppError::ShareUnreachable(_)) => {
            // Chưa fetch được và chưa có ref: lần ghép chưa đổi gì.
            clear_mark(ctx);
            Ok(None)
        }
        Err(err) => Err(err),
    }
}

fn prepare_inner(
    ctx: &Ctx,
    share: &str,
    resume: Option<AttachMark>,
) -> Result<AttachSession, AppError> {
    let project = ctx
        .project_path()
        .ok_or(AppError::Message("project".into()))?;
    let resumed = resume.is_some();
    let info = git::repo_info(&ctx.git);
    if info.has_commit {
        git::require_writable(&ctx.git)?;
        if info.branch.is_empty() {
            return Err(AppError::NotOnMain);
        }
        if ctx.git.marker_exists("MERGE_HEAD") {
            return Err(AppError::Conflict);
        }
    }
    project::ensure_repo(ctx)?;

    let mark = match resume {
        Some(mark) => mark,
        None => {
            let moved = util::stamp_now();
            let backup_branch = if git::repo_info(&ctx.git).has_commit {
                Some(format!("truoc-ghep-{moved}"))
            } else {
                None
            };
            let had = [".gitignore", ".gitattributes"]
                .into_iter()
                .filter(|name| project.join(name).exists())
                .map(str::to_string)
                .collect();
            let mark = AttachMark {
                share: share.to_string(),
                backup_branch,
                moved,
                had,
                checked_out: Vec::new(),
            };
            save_mark(ctx, &mark)?;
            mark
        }
    };

    let backup = match &mark.backup_branch {
        Some(name) if branch_exists(ctx, name) => Some(name.clone()),
        Some(name) => {
            let output = ctx
                .git
                .run(GitCall::new(["branch", name, git::LOCAL]).log(LogMode::Always))?;
            if output.code != 0 {
                if !resumed {
                    clear_mark(ctx);
                }
                return Err(classify("", &output));
            }
            Some(name.clone())
        }
        None => None,
    };

    let reference = share_ref(&mark.share);
    let have_ref = git::rev_parse(&ctx.git, &reference).is_ok();
    if let Err(err) = fetch_share(ctx, &mark.share) {
        if !have_ref {
            if backup.is_some() && !resumed {
                drop_backup(ctx, backup.as_deref());
            }
            if !resumed {
                clear_mark(ctx);
            }
            return Err(err);
        }
        // Đã có ref từ lần trước: làm tiếp khi ổ tạm không tới.
    }
    if git::rev_parse(&ctx.git, &reference).is_err() {
        if !resumed {
            drop_backup(ctx, backup.as_deref());
            clear_mark(ctx);
        }
        return Err(AppError::EmptyShare);
    }
    if backup.is_some() && git::merge_base(&ctx.git, git::LOCAL, &reference)?.is_some() {
        if !resumed {
            drop_backup(ctx, backup.as_deref());
            clear_mark(ctx);
        }
        return Err(AppError::Message("related".into()));
    }

    let meta_paths: Vec<String> = mark.had.clone();
    util::require_writable_files(&project, &meta_paths)?;

    if let Err(err) = point_branch(ctx, &reference) {
        if !resumed {
            cancel_git(ctx, backup.as_deref());
            clear_mark(ctx);
        }
        return Err(err);
    }
    let saved = match install_meta(ctx, &project, &reference, &mark) {
        Ok(saved) => saved,
        Err(err) => {
            if !resumed {
                cancel_git(ctx, backup.as_deref());
                clear_mark(ctx);
            }
            return Err(err);
        }
    };
    let entries = match git::status_entries(&ctx.git) {
        Ok(entries) => entries,
        Err(err) => {
            if !resumed {
                rollback(ctx, &project, &saved, backup.as_deref());
                clear_mark(ctx);
            }
            return Err(err);
        }
    };
    let mut files: Vec<AttachFile> = entries
        .into_iter()
        .filter_map(classify_entry)
        .filter(|file| file.path != ".gitignore" && file.path != ".gitattributes")
        .collect();
    mark_binary(ctx, &mut files)?;
    Ok(AttachSession {
        share: mark.share,
        files,
        backup,
        resumed,
        checked_out: mark.checked_out,
        saved,
        moved: mark.moved,
    })
}

/// Lấy những file chỉ có trên ổ vào thư mục. Phần còn lệch để nguyên, xử lý ở tab Đang sửa.
/// `Ok(true)` khi thư mục đã khớp ổ, lần ghép kết thúc.
pub fn adopt_missing(ctx: &Ctx, session: &mut AttachSession) -> Result<bool, AppError> {
    let mut done = session.checked_out.clone();
    for file in &session.files {
        if file.group != AttachGroup::OnlyShare {
            continue;
        }
        if done.iter().any(|path| util::same_rel(path, &file.path)) {
            continue;
        }
        let output = ctx.git.run(
            GitCall::new(["checkout", "HEAD", "--", &file.path])
                .literal()
                .log(LogMode::Always),
        )?;
        if output.code != 0 {
            session.checked_out = done.clone();
            let _ = persist_checked(ctx, &done);
            return Err(classify("", &output));
        }
        done.push(file.path.clone());
        session.checked_out = done.clone();
        persist_checked(ctx, &done)?;
    }
    session.checked_out = done;
    if working_files::list(ctx)?.is_empty() {
        clear_mark(ctx);
        return Ok(true);
    }
    Ok(false)
}

pub fn complete(ctx: &Ctx) {
    clear_mark(ctx);
}

pub fn apply(ctx: &Ctx, session: &AttachSession) -> Result<(), AppError> {
    let project = ctx
        .project_path()
        .ok_or(AppError::Message("project".into()))?;
    let mut check = Vec::new();
    for file in &session.files {
        match (file.group, file.take_share) {
            (AttachGroup::OnlyLocal, true) | (AttachGroup::Both, true) => {
                check.push(file.path.clone());
            }
            (AttachGroup::OnlyShare, true) => {}
            _ => {}
        }
    }
    util::require_writable_files(&project, &check)?;
    let reference = share_ref(&session.share);
    for file in &session.files {
        match (file.group, file.take_share) {
            (AttachGroup::OnlyLocal, true) => {
                let src = project_join(&project, &file.path);
                if src.exists() {
                    let dest = util::aside_slot(&ctx.paths, &session.moved, &file.path);
                    util::move_tree_file(&src, &dest)?;
                }
            }
            (AttachGroup::OnlyShare, true) | (AttachGroup::Both, true) => {
                let output = ctx.git.run(
                    GitCall::new(["checkout", &reference, "--", &file.path])
                        .literal()
                        .log(LogMode::Always),
                )?;
                if output.code != 0 {
                    return Err(classify("", &output));
                }
            }
            _ => {}
        }
    }
    clear_mark(ctx);
    Ok(())
}

pub fn file_diff(
    ctx: &Ctx,
    session: &AttachSession,
    path: &str,
) -> Result<crate::model::DiffText, AppError> {
    let rel = util::rel_slash(path);
    let Some(file) = session
        .files
        .iter()
        .find(|file| util::same_rel(&file.path, &rel))
    else {
        return Err(AppError::Message("attach".into()));
    };
    let missing = match file.group {
        AttachGroup::OnlyLocal => "left",
        AttachGroup::OnlyShare => "right",
        AttachGroup::Both => "",
    };
    if file.binary {
        let mut diff = working_files::binary_diff();
        diff.missing = missing.to_string();
        return Ok(diff);
    }
    let mut diff = match file.group {
        AttachGroup::OnlyLocal => {
            let project = ctx
                .project_path()
                .ok_or(AppError::Message("project".into()))?;
            let bytes = std::fs::read(project_join(&project, &file.path)).unwrap_or_default();
            working_files::plain_file(&bytes)
        }
        AttachGroup::OnlyShare => {
            working_files::plain_file(&blob_at(ctx, &format!("HEAD:{}", file.path))?)
        }
        AttachGroup::Both => working_files::load_diff(
            ctx,
            vec![
                "diff".into(),
                "-U3".into(),
                "HEAD".into(),
                "--".into(),
                file.path.clone(),
            ],
        )?,
    };
    diff.missing = missing.to_string();
    Ok(diff)
}

fn blob_at(ctx: &Ctx, spec: &str) -> Result<Vec<u8>, AppError> {
    let output = ctx.git.run(
        GitCall::new(["cat-file", "blob", spec])
            .log(LogMode::Silent)
            .ok_codes(&[0, 128]),
    )?;
    if output.code != 0 {
        return Err(classify("", &output));
    }
    Ok(output.stdout)
}

pub fn cancel(ctx: &Ctx, session: &AttachSession) {
    if let Some(project) = ctx.project_path() {
        rollback(ctx, &project, &session.saved, session.backup.as_deref());
        for rel in &session.checked_out {
            let _ = std::fs::remove_file(project_join(&project, rel));
        }
    }
    clear_mark(ctx);
}

fn persist_checked(ctx: &Ctx, paths: &[String]) -> Result<(), AppError> {
    let Some(mut mark) = load_mark(ctx) else {
        return Err(AppError::Message("attach".into()));
    };
    mark.checked_out = paths.to_vec();
    save_mark(ctx, &mark)
}

fn classify_entry(entry: StatusEntry) -> Option<AttachFile> {
    let path = util::rel_slash(&entry.path);
    let (group, status, take_share) = if entry.x == b'?' || entry.y == b'?' {
        (AttachGroup::OnlyLocal, FileStatus::Added, false)
    } else if entry.x == b'D' || entry.y == b'D' {
        (AttachGroup::OnlyShare, FileStatus::Deleted, true)
    } else if entry.x == b'M' || entry.y == b'M' {
        (AttachGroup::Both, FileStatus::Modified, false)
    } else {
        return None;
    };
    Some(AttachFile {
        path,
        group,
        status,
        take_share,
        binary: false,
    })
}

fn mark_binary(ctx: &Ctx, files: &mut [AttachFile]) -> Result<(), AppError> {
    let output = ctx.git.run(
        GitCall::new(["diff", "--numstat", "-z", "HEAD"])
            .log(LogMode::Silent)
            .ok_codes(&[0, 1]),
    )?;
    if output.code > 1 {
        return Err(classify("", &output));
    }
    let mut binary = Vec::new();
    for row in output.stdout_text().split('\0') {
        if let Some(path) = row.strip_prefix("-\t-\t") {
            if !path.is_empty() {
                binary.push(util::rel_slash(path));
            }
        }
    }
    let project = ctx.project_path();
    for file in files.iter_mut() {
        file.binary = if file.group == AttachGroup::OnlyLocal {
            project
                .as_ref()
                .and_then(|root| std::fs::read(project_join(root, &file.path)).ok())
                .is_some_and(|bytes| util::looks_binary(&bytes))
        } else {
            binary.iter().any(|path| util::same_rel(path, &file.path))
        };
    }
    Ok(())
}

fn point_branch(ctx: &Ctx, reference: &str) -> Result<(), AppError> {
    let first = ctx
        .git
        .run(GitCall::new(["reset", "--mixed", reference]).log(LogMode::Always))?;
    if first.code == 0 {
        return Ok(());
    }
    let branch = git::branch_name(&ctx.git);
    if branch.is_empty() {
        return Err(AppError::NotOnMain);
    }
    let update = ctx.git.run(
        GitCall::new(["update-ref", &format!("refs/heads/{branch}"), reference])
            .worktree(false)
            .log(LogMode::Always),
    )?;
    if update.code != 0 {
        return Err(classify("", &update));
    }
    let second = ctx
        .git
        .run(GitCall::new(["reset", "--mixed", reference]).log(LogMode::Always))?;
    if second.code != 0 {
        return Err(classify("", &second));
    }
    Ok(())
}

fn install_meta(
    ctx: &Ctx,
    project: &Path,
    reference: &str,
    mark: &AttachMark,
) -> Result<Vec<SavedMeta>, AppError> {
    let mut saved = Vec::new();
    for name in [".gitignore", ".gitattributes"] {
        let path = project.join(name);
        let aside_dest = util::aside_slot(&ctx.paths, &mark.moved, name);
        let already = aside_dest.is_file();
        let had = mark.had.iter().any(|item| item == name);
        let aside = if already {
            Some(aside_dest)
        } else if path.exists() && had {
            util::move_tree_file(&path, &aside_dest)?;
            Some(aside_dest)
        } else if path.exists() && !had {
            // Resume mà file đánh dấu thiếu: vẫn đưa bản đang có sang một bên.
            util::move_tree_file(&path, &aside_dest)?;
            Some(aside_dest)
        } else {
            None
        };
        let output = ctx.git.run(
            GitCall::new(["checkout", reference, "--", name])
                .literal()
                .log(LogMode::Always)
                .ok_codes(&[0, 1]),
        )?;
        if output.code != 0 {
            if let Some(aside) = &aside {
                let _ = util::move_tree_file(aside, &path);
            }
            saved.push(SavedMeta {
                name: name.into(),
                aside: None,
                created: false,
            });
            continue;
        }
        saved.push(SavedMeta {
            name: name.into(),
            aside,
            created: !had && !already,
        });
    }
    Ok(saved)
}

fn rollback(ctx: &Ctx, project: &Path, saved: &[SavedMeta], backup: Option<&str>) {
    for meta in saved {
        let path = project.join(&meta.name);
        if let Some(aside) = &meta.aside {
            let _ = std::fs::remove_file(&path);
            let _ = util::move_tree_file(aside, &path);
        } else if meta.created {
            let _ = std::fs::remove_file(&path);
        }
    }
    cancel_git(ctx, backup);
}

fn cancel_git(ctx: &Ctx, backup: Option<&str>) {
    if let Some(branch) = backup {
        let _ = ctx
            .git
            .run(GitCall::new(["reset", "--mixed", branch]).log(LogMode::Always));
        let _ = ctx
            .git
            .run(GitCall::new(["branch", "-D", branch]).log(LogMode::Always));
        return;
    }
    let _ = ctx.git.run(
        GitCall::new(["update-ref", "-d", "refs/heads/main"])
            .worktree(false)
            .log(LogMode::Always)
            .ok_codes(&[0, 1]),
    );
    let _ = ctx
        .git
        .run(GitCall::new(["read-tree", "--empty"]).log(LogMode::Always));
}

fn drop_backup(ctx: &Ctx, backup: Option<&str>) {
    if let Some(branch) = backup {
        let _ = ctx
            .git
            .run(GitCall::new(["branch", "-D", branch]).log(LogMode::Always));
    }
}

fn branch_exists(ctx: &Ctx, name: &str) -> bool {
    ctx.git
        .run(
            GitCall::new([
                "show-ref",
                "--verify",
                "--quiet",
                &format!("refs/heads/{name}"),
            ])
            .worktree(false)
            .log(LogMode::Silent)
            .ok_codes(&[0, 1]),
        )
        .map(|out| out.code == 0)
        .unwrap_or(false)
}

fn mark_path(ctx: &Ctx) -> Option<PathBuf> {
    ctx.project_path()
        .map(|project| project.join(".gitonlan").join("attach.json"))
}

fn load_mark(ctx: &Ctx) -> Option<AttachMark> {
    let path = mark_path(ctx)?;
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn save_mark(ctx: &Ctx, mark: &AttachMark) -> Result<(), AppError> {
    let project = ctx
        .project_path()
        .ok_or(AppError::Message("project".into()))?;
    let dir = project.join(".gitonlan");
    std::fs::create_dir_all(&dir)?;
    let dest = dir.join("attach.json");
    let tmp = dir.join("attach.json.tmp");
    let bytes =
        serde_json::to_vec_pretty(mark).map_err(|err| AppError::Message(err.to_string()))?;
    util::atomic_write(&dest, &tmp, &bytes).map_err(|_| AppError::DataNotWritable)
}

fn clear_mark(ctx: &Ctx) {
    if let Some(path) = mark_path(ctx) {
        let _ = std::fs::remove_file(path);
    }
}
