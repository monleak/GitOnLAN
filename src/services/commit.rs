use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitCall, LogMode, author_config, classify};
use crate::l10n::{self, Strings};
use crate::model::{CommitKind, ShareOutcome};
use crate::services::pull;
use crate::services::push::{self, PushReport};
use crate::util::rel_slash;

pub struct SendReport {
    pub committed: bool,
    #[allow(dead_code)]
    pub message: String,
    pub push: Option<PushReport>,
    pub branch: String,
}

pub fn preview_message(
    ctx: &Ctx,
    kind: CommitKind,
    summary: &str,
    part: &str,
    changed: &str,
    reason: &str,
) -> String {
    let strings = Strings::load(ctx.language());
    l10n::commit_message(&strings, kind, summary, part, changed, reason)
}

pub fn send(
    ctx: &Ctx,
    kind: CommitKind,
    summary: &str,
    part: &str,
    changed: &str,
    reason: &str,
    choice: &dyn Fn(&str, &crate::model::LockInfo) -> crate::model::LockAction,
) -> Result<SendReport, AppError> {
    git::require_writable(&ctx.git)?;
    let author = ctx.author();
    if author.trim().is_empty() {
        return Err(AppError::NoAuthor);
    }
    let message = preview_message(ctx, kind, summary, part, changed, reason);
    if summary.trim().is_empty() {
        return Err(AppError::NothingToCommit);
    }
    let branch = git::repo_info(&ctx.git).branch;
    if branch == "main" {
        let ahead = pull::shares_ahead(ctx)?;
        if !ahead.is_empty() {
            return Ok(SendReport {
                committed: false,
                message,
                push: Some(PushReport {
                    items: ahead
                        .into_iter()
                        .map(|share| (share, ShareOutcome::Newer))
                        .collect(),
                }),
                branch,
            });
        }
    }
    commit_index(ctx, &author, &message)?;
    let push = if !branch.is_empty() {
        Some(push::push_all(ctx, choice)?)
    } else {
        None
    };
    Ok(SendReport {
        committed: true,
        message,
        push,
        branch,
    })
}

pub fn commit_index(ctx: &Ctx, author: &str, message: &str) -> Result<(), AppError> {
    let added = ctx
        .git
        .run(GitCall::new(["add", "-A"]).log(LogMode::Always))?;
    if added.code != 0 {
        return Err(classify("", &added));
    }
    let local_only: Vec<String> = ctx
        .read_config()
        .local_only
        .into_iter()
        .map(|path| rel_slash(&path))
        .collect();
    if !local_only.is_empty() {
        let mut args = vec!["reset".to_string(), "-q".into(), "--".into()];
        args.extend(local_only);
        let reset = ctx
            .git
            .run(GitCall::new(args).literal().log(LogMode::Always))?;
        if reset.code != 0 {
            return Err(classify("", &reset));
        }
    }
    let quiet = ctx.git.run(
        GitCall::new(["diff", "--cached", "--quiet"])
            .log(LogMode::Silent)
            .ok_codes(&[0, 1]),
    )?;
    if quiet.code == 0 {
        return Err(AppError::NothingToCommit);
    }
    if quiet.code != 1 {
        return Err(classify("", &quiet));
    }
    let committed = ctx.git.run(author_config(
        GitCall::new(["commit", "--cleanup=verbatim", "-m", message]).log(LogMode::Always),
        author,
    ))?;
    if committed.code != 0 {
        return Err(classify("", &committed));
    }
    Ok(())
}

pub fn outcomes_need_pull(items: &[(String, ShareOutcome)]) -> bool {
    items
        .iter()
        .any(|(_, outcome)| matches!(outcome, ShareOutcome::Newer))
}
