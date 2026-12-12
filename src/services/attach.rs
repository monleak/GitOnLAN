use std::path::{Path, PathBuf};

use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitCall, LogMode, StatusEntry, classify};
use crate::model::{AttachGroup, FileStatus};
use crate::services::project;
use crate::services::push::fetch_share;
use crate::util::{self, project_join, share_ref};

#[derive(Clone, Debug)]
pub struct AttachFile {
    pub path: String,
    pub group: AttachGroup,
    #[allow(dead_code)]
    pub status: FileStatus,
    pub take_share: bool,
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
    saved: Vec<SavedMeta>,
}

pub fn prepare(ctx: &Ctx, share: &str) -> Result<AttachSession, AppError> {
    let project = ctx
        .project_path()
        .ok_or(AppError::Message("project".into()))?;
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
    let backup = if git::repo_info(&ctx.git).has_commit {
        let name = format!("truoc-ghep-{}", util::stamp_now());
        let output = ctx
            .git
            .run(GitCall::new(["branch", &name, git::LOCAL]).log(LogMode::Always))?;
        if output.code != 0 {
            return Err(classify("", &output));
        }
        Some(name)
    } else {
        None
    };
    if let Err(err) = fetch_share(ctx, share) {
        drop_backup(ctx, backup.as_deref());
        return Err(err);
    }
    let reference = share_ref(share);
    if git::rev_parse(&ctx.git, &reference).is_err() {
        drop_backup(ctx, backup.as_deref());
        return Err(AppError::EmptyShare);
    }
    if backup.is_some() && git::merge_base(&ctx.git, git::LOCAL, &reference)?.is_some() {
        drop_backup(ctx, backup.as_deref());
        return Err(AppError::Message("related".into()));
    }
    if let Err(err) = point_branch(ctx, &reference) {
        cancel_git(ctx, backup.as_deref());
        return Err(err);
    }
    let saved = match install_meta(ctx, &project, &reference) {
        Ok(saved) => saved,
        Err(err) => {
            cancel_git(ctx, backup.as_deref());
            return Err(err);
        }
    };
    let entries = match git::status_entries(&ctx.git) {
        Ok(entries) => entries,
        Err(err) => {
            rollback(ctx, &project, &saved, backup.as_deref());
            return Err(err);
        }
    };
    let files = entries
        .into_iter()
        .filter_map(classify_entry)
        .filter(|file| file.path != ".gitignore" && file.path != ".gitattributes")
        .collect();
    Ok(AttachSession {
        share: share.to_string(),
        files,
        backup,
        saved,
    })
}

pub fn apply(ctx: &Ctx, session: &AttachSession) -> Result<(), AppError> {
    let project = ctx
        .project_path()
        .ok_or(AppError::Message("project".into()))?;
    let reference = share_ref(&session.share);
    for file in &session.files {
        match (file.group, file.take_share) {
            (AttachGroup::OnlyLocal, true) => {
                let src = project_join(&project, &file.path);
                if src.exists() {
                    let dest = util::aside_path(&ctx.paths, &file.path);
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
    Ok(())
}

pub fn cancel(ctx: &Ctx, session: &AttachSession) {
    if let Some(project) = ctx.project_path() {
        rollback(ctx, &project, &session.saved, session.backup.as_deref());
    }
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
    })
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

fn install_meta(ctx: &Ctx, project: &Path, reference: &str) -> Result<Vec<SavedMeta>, AppError> {
    let mut saved = Vec::new();
    for name in [".gitignore", ".gitattributes"] {
        let path = project.join(name);
        let had = path.exists();
        let aside = if had {
            let dest = util::aside_path(&ctx.paths, name);
            util::move_tree_file(&path, &dest)?;
            Some(dest)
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
            created: !had,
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
