use std::path::Path;

use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitCall, LogMode, author_config, classify};
use crate::l10n::Strings;
use crate::model::{LockAction, LockInfo, ShareOutcome};
use crate::services::commit::commit_index;
use crate::services::project;
use crate::services::push::{self, hold_lock};
use crate::services::share_probe::can_reach;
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
    let path = std::path::PathBuf::from(share.trim());
    if !path.exists() || is_empty_dir(&path) {
        return push::init_bare(ctx, share);
    }
    if is_bare_repo(&path) {
        return Ok(());
    }
    Err(AppError::ShareOccupied(share.to_string()))
}

fn is_empty_dir(path: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(path) else {
        return false;
    };
    entries.flatten().next().is_none()
}

fn is_bare_repo(path: &Path) -> bool {
    path.join("HEAD").is_file() && path.join("objects").is_dir() && path.join("refs").is_dir()
}

fn write_meta(project: &Path, patterns: &[String]) -> Result<(), AppError> {
    let ignore = patterns
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\r\n");
    let ignore = if ignore.is_empty() {
        "\r\n".into()
    } else {
        format!("{ignore}\r\n")
    };
    std::fs::write(project.join(".gitignore"), ignore)?;
    std::fs::write(project.join(".gitattributes"), "* text=auto eol=crlf\r\n")?;
    Ok(())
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
    if let Err(err) = push::init_bare(ctx, share) {
        return push::outcome_from(err);
    }
    let lock = match hold_lock(ctx, share, choice) {
        Ok(lock) => lock,
        Err(outcome) => return outcome,
    };
    let url = util::to_git_url(share);
    let output = match ctx.git.run(author_config(
        GitCall::new(["push", &url, "HEAD:refs/heads/main"])
            .worktree(false)
            .label(share)
            .log(LogMode::Always),
        &ctx.author(),
    )) {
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
