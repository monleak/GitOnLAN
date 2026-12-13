use std::path::Path;
use std::sync::atomic::Ordering;

use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitCall, LogMode, author_config, classify};
use crate::l10n::Strings;
use crate::model::{LockAction, LockInfo, ShareOutcome};
use crate::services::commit::commit_index;
use crate::services::project;
use crate::services::push::{self, hold_lock};
use crate::services::share_probe::{self, FolderState, can_reach};
use crate::util;

pub struct FirstReport {
    pub outcomes: Vec<(String, ShareOutcome)>,
}

pub fn create_first(
    ctx: &Ctx,
    patterns: &[String],
    progress: &dyn Fn(&str),
    choice: &dyn Fn(&str, &LockInfo) -> LockAction,
) -> Result<FirstReport, AppError> {
    let author = ctx.author();
    if author.trim().is_empty() {
        return Err(AppError::NoAuthor);
    }
    let project = ctx
        .project_path()
        .ok_or(AppError::Message("project".into()))?;
    if git::repo_info(&ctx.git).has_commit {
        return Err(AppError::Message("repo-exists".into()));
    }
    let shares = ctx.read_config().shares;
    for share in &shares {
        progress(share);
        if !can_reach(share) {
            continue;
        }
        if push::remote_has_commits(ctx, share)? {
            return Err(AppError::ShareHasHistory(share.clone()));
        }
    }

    let old_ignore = std::fs::read(project.join(".gitignore")).ok();
    let old_attr = std::fs::read(project.join(".gitattributes")).ok();
    let result = (|| {
        project::ensure_repo(ctx)?;
        write_meta(&project, patterns)?;
        let message = Strings::load(ctx.language()).get("msg.initial");
        commit_index(ctx, &author, &message)?;
        Ok::<(), AppError>(())
    })();
    if let Err(err) = result {
        restore_meta(&project, ".gitignore", old_ignore);
        restore_meta(&project, ".gitattributes", old_attr);
        return Err(err);
    }

    let mut outcomes = Vec::new();
    for share in &shares {
        progress(share);
        if !can_reach(share) {
            outcomes.push((share.clone(), ShareOutcome::Unreachable));
            continue;
        }
        outcomes.push((share.clone(), publish(ctx, share, choice)));
    }
    Ok(FirstReport { outcomes })
}

pub fn seed_empty(
    ctx: &Ctx,
    share: &str,
    choice: &dyn Fn(&str, &LockInfo) -> LockAction,
) -> Result<ShareOutcome, AppError> {
    git::require_writable(&ctx.git)?;
    if !git::on_branch(&ctx.git) {
        return Err(AppError::NotOnMain);
    }
    prepare_bare(ctx, share)?;
    Ok(publish(ctx, share, choice))
}

fn prepare_bare(ctx: &Ctx, share: &str) -> Result<(), AppError> {
    match share_probe::folder_state(share) {
        FolderState::Empty => push::init_bare(ctx, share),
        FolderState::Repo => Ok(()),
        FolderState::Occupied => Err(AppError::ShareOccupied(share.to_string())),
        FolderState::Denied => Err(AppError::Permission(share.to_string())),
        FolderState::Missing | FolderState::Unknown => {
            Err(AppError::ShareMissing(share.to_string()))
        }
    }
}

fn write_meta(project: &Path, patterns: &[String]) -> Result<(), AppError> {
    let wanted: Vec<&str> = patterns
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .collect();
    append_missing(project.join(".gitignore"), &wanted)?;
    append_missing(project.join(".gitattributes"), &["* text=auto eol=crlf"])?;
    Ok(())
}

/// File đã có thì giữ nguyên dòng cũ, chỉ thêm dòng còn thiếu. So từng dòng sau khi
/// bỏ khoảng trắng hai đầu.
fn append_missing(path: std::path::PathBuf, lines: &[&str]) -> Result<(), AppError> {
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let have: std::collections::HashSet<&str> = existing
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let missing: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| !line.is_empty() && !have.contains(line))
        .collect();
    if missing.is_empty() {
        if !path.exists() {
            std::fs::write(&path, "\r\n")?;
        }
        return Ok(());
    }
    let mut body = existing;
    if !body.is_empty() && !body.ends_with(['\n', '\r']) {
        body.push_str("\r\n");
    }
    for line in missing {
        body.push_str(line);
        body.push_str("\r\n");
    }
    std::fs::write(path, body)?;
    Ok(())
}

/// Các mẫu gợi ý đã có trong `.gitignore` của thư mục, để hộp thoại đánh dấu Đã có.
pub fn present_patterns(project: &Path, patterns: &[&str]) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(project.join(".gitignore")) else {
        return Vec::new();
    };
    let have: std::collections::HashSet<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    patterns
        .iter()
        .copied()
        .filter(|line| have.contains(line))
        .map(str::to_string)
        .collect()
}

fn restore_meta(project: &Path, name: &str, previous: Option<Vec<u8>>) {
    let path = project.join(name);
    match previous {
        Some(bytes) => {
            let _ = std::fs::write(path, bytes);
        }
        None => {
            let _ = std::fs::remove_file(path);
        }
    }
}

pub fn publish(
    ctx: &Ctx,
    share: &str,
    choice: &dyn Fn(&str, &LockInfo) -> LockAction,
) -> ShareOutcome {
    match share_probe::folder_state(share) {
        FolderState::Missing | FolderState::Unknown => return ShareOutcome::Missing,
        FolderState::Denied => {
            return ShareOutcome::Failed(AppError::Permission(share.to_string()).to_string());
        }
        FolderState::Occupied => return ShareOutcome::Occupied,
        FolderState::Empty | FolderState::Repo => {}
    }
    if let Err(err) = push::init_bare(ctx, share) {
        return push::outcome_from(err);
    }
    let lock = match hold_lock(ctx, share, choice) {
        Ok(lock) => lock,
        Err(outcome) => return outcome,
    };
    let url = util::to_git_url(share);
    let mut call = author_config(
        GitCall::new(["push", &url, "HEAD:refs/heads/main"])
            .worktree(false)
            .label(share)
            .log(LogMode::Always),
        &ctx.author(),
    );
    if ctx.busy.load(Ordering::SeqCst) {
        call = call.cancel(ctx.cancel.clone());
    }
    let output = match ctx.git.run(call) {
        Ok(output) => output,
        Err(err) => {
            drop(lock);
            return push::outcome_from(err);
        }
    };
    drop(lock);
    if output.code == 0 {
        push::note_pushed(ctx, share, "HEAD");
        ShareOutcome::Pushed
    } else {
        push::outcome_from(classify(share, &output))
    }
}
