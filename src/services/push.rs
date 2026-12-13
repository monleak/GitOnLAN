use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitCall, LogMode, classify};
use crate::model::{LockAction, LockInfo, ShareOutcome};
use crate::services::share_lock::{self, ShareLock};
use crate::services::share_probe::{self, FolderState, can_reach};
use crate::util::{self, share_ref};

pub struct PushReport {
    pub items: Vec<(String, ShareOutcome)>,
}

pub fn push_all(
    ctx: &Ctx,
    choice: &dyn Fn(&str, &LockInfo) -> LockAction,
) -> Result<PushReport, AppError> {
    push_listed(ctx, &[], choice)
}

/// `only` rỗng thì đẩy mọi ổ đã khai. Có danh sách thì chỉ đẩy các đường dẫn đó.
pub fn push_listed(
    ctx: &Ctx,
    only: &[String],
    choice: &dyn Fn(&str, &LockInfo) -> LockAction,
) -> Result<PushReport, AppError> {
    git::require_writable(&ctx.git)?;
    if !git::on_branch(&ctx.git) {
        return Err(AppError::NotOnMain);
    }
    let known = ctx.read_config().shares;
    let wanted: Vec<String> = if only.is_empty() {
        known.clone()
    } else {
        only.iter()
            .filter(|url| known.iter().any(|have| have == *url))
            .cloned()
            .collect()
    };
    let mut shares = Vec::new();
    for share in wanted {
        if !shares.contains(&share) {
            shares.push(share);
        }
    }
    if shares.is_empty() {
        return Err(AppError::NoShares);
    }
    let mut items = Vec::new();
    for share in shares {
        if ctx.cancel.load(Ordering::SeqCst) {
            items.push((share, ShareOutcome::Cancelled));
            break;
        }
        let outcome = push_one(ctx, &share, git::LOCAL, None, choice);
        let stop = matches!(outcome, ShareOutcome::Cancelled);
        items.push((share, outcome));
        if stop {
            break;
        }
    }
    Ok(PushReport { items })
}

pub fn push_one(
    ctx: &Ctx,
    share: &str,
    src: &str,
    lease: Option<&str>,
    choice: &dyn Fn(&str, &LockInfo) -> LockAction,
) -> ShareOutcome {
    if !can_reach(share) {
        return ShareOutcome::Unreachable;
    }
    if lease.is_none() {
        match fetch_share(ctx, share) {
            Ok(()) => {}
            Err(AppError::EmptyShare) => return empty_outcome(share),
            Err(err) => return outcome_from(err),
        }
        match compare_before_push(ctx, share) {
            Ok(Compare::Same) => return ShareOutcome::Pushed,
            Ok(Compare::RemoteAhead) => return ShareOutcome::Newer,
            Ok(Compare::Unrelated) => return ShareOutcome::Unrelated,
            Ok(Compare::CanPush) => {}
            Err(err) => return outcome_from(err),
        }
    }
    push_exact(ctx, share, src, lease, choice)
}

pub fn push_exact(
    ctx: &Ctx,
    share: &str,
    src: &str,
    lease: Option<&str>,
    choice: &dyn Fn(&str, &LockInfo) -> LockAction,
) -> ShareOutcome {
    if !can_reach(share) {
        return ShareOutcome::Unreachable;
    }
    let lock = match hold_lock(ctx, share, choice) {
        Ok(lock) => lock,
        Err(outcome) => return outcome,
    };
    let outcome = push_ref(ctx, share, src, lease);
    drop(lock);
    outcome
}

enum Compare {
    Same,
    RemoteAhead,
    Unrelated,
    CanPush,
}

fn compare_before_push(ctx: &Ctx, share: &str) -> Result<Compare, AppError> {
    let remote = git::rev_parse(&ctx.git, &share_ref(share))?;
    let local = git::rev_parse(&ctx.git, git::LOCAL)?;
    if remote == local {
        return Ok(Compare::Same);
    }
    if git::merge_base(&ctx.git, git::LOCAL, &share_ref(share))?.is_none() {
        return Ok(Compare::Unrelated);
    }
    if git::is_ancestor(&ctx.git, &remote, git::LOCAL)? {
        Ok(Compare::CanPush)
    } else {
        Ok(Compare::RemoteAhead)
    }
}

pub fn fetch_share(ctx: &Ctx, share: &str) -> Result<(), AppError> {
    fetch_share_limited(ctx, share, None)
}

/// `timeout` chỉ dùng cho lượt đọc ổ tự động. Việc do người dùng bấm nhận cờ huỷ.
pub fn fetch_share_limited(
    ctx: &Ctx,
    share: &str,
    timeout: Option<Duration>,
) -> Result<(), AppError> {
    if !can_reach(share) {
        return Err(AppError::ShareUnreachable(share.to_string()));
    }
    let url = util::to_git_url(share);
    let spec = format!("+refs/heads/main:{}", share_ref(share));
    let mut call = GitCall::new(["fetch", &url, &spec])
        .worktree(false)
        .label(share)
        .log(LogMode::Silent);
    if let Some(limit) = timeout {
        call = call.timeout(limit);
    }
    if ctx.busy.load(Ordering::SeqCst) {
        call = call.cancel(ctx.cancel.clone());
    }
    let output = ctx.git.run(call)?;
    if output.code == 0 {
        Ok(())
    } else if empty_remote(&output.stderr_text()) {
        Err(AppError::EmptyShare)
    } else {
        ctx.log.line(&format!("{share}\tfetch\t{}", output.code));
        Err(classify(share, &output))
    }
}

fn empty_outcome(share: &str) -> ShareOutcome {
    match share_probe::folder_state(share) {
        FolderState::Missing => ShareOutcome::Missing,
        FolderState::Occupied => ShareOutcome::Occupied,
        FolderState::Denied => {
            ShareOutcome::Failed(AppError::Permission(share.to_string()).to_string())
        }
        FolderState::Unknown => ShareOutcome::Failed(String::new()),
        FolderState::Empty | FolderState::Repo => ShareOutcome::Empty,
    }
}

pub fn empty_remote(text: &str) -> bool {
    let text = text.to_lowercase();
    text.contains("couldn't find remote ref")
        || text.contains("could not find remote ref")
        || text.contains("does not appear to be a git repository")
        || text.contains("not a git repository")
        || (text.contains("repository") && text.contains("does not exist"))
}

pub fn remote_has_commits(ctx: &Ctx, share: &str) -> Result<bool, AppError> {
    if !can_reach(share) {
        return Err(AppError::ShareUnreachable(share.to_string()));
    }
    let url = util::to_git_url(share);
    let output = ctx.git.run(
        GitCall::new(["ls-remote", &url, "refs/heads/main"])
            .repo(false)
            .worktree(false)
            .label(share)
            .log(LogMode::OnError)
            .ok_codes(&[0, 2, 128]),
    )?;
    if output.code != 0 {
        return Ok(false);
    }
    let line = output.stdout_trimmed();
    let oid = line.split_whitespace().next().unwrap_or("");
    Ok(oid.len() >= 7 && oid.chars().all(|ch| ch.is_ascii_hexdigit()))
}

fn push_ref(ctx: &Ctx, share: &str, src: &str, lease: Option<&str>) -> ShareOutcome {
    let url = util::to_git_url(share);
    let mut args = vec!["push".to_string()];
    if let Some(oid) = lease {
        args.push(format!("--force-with-lease=refs/heads/main:{oid}"));
    }
    args.push(url);
    args.push(format!("{src}:refs/heads/main"));
    let mut call = GitCall::new(args)
        .worktree(false)
        .label(share)
        .log(LogMode::Always);
    if ctx.busy.load(Ordering::SeqCst) {
        call = call.cancel(ctx.cancel.clone());
    }
    let output = match ctx.git.run(call) {
        Ok(output) => output,
        Err(AppError::Cancelled) => return ShareOutcome::Cancelled,
        Err(err) => return outcome_from(err),
    };
    if output.code == 0 {
        note_pushed(ctx, share, src);
        ShareOutcome::Pushed
    } else {
        outcome_from(classify(share, &output))
    }
}

/// Trỏ ref của ổ tới commit vừa đẩy. Lịch sử và cột commit trên ổ đọc ref này,
/// không chờ lần fetch sau.
pub fn note_pushed(ctx: &Ctx, share: &str, src: &str) {
    let Ok(oid) = git::rev_parse(&ctx.git, src) else {
        return;
    };
    let reference = share_ref(share);
    let _ = ctx.git.run(
        GitCall::new(["update-ref", &reference, &oid])
            .worktree(false)
            .label(share)
            .log(LogMode::Silent),
    );
}

pub fn hold_lock(
    ctx: &Ctx,
    share: &str,
    choice: &dyn Fn(&str, &LockInfo) -> LockAction,
) -> Result<ShareLock, ShareOutcome> {
    loop {
        match share_lock::try_acquire(share, &ctx.machine, &ctx.author()) {
            Ok(lock) => return Ok(lock),
            Err(AppError::Locked(info)) => match choice(share, &info) {
                LockAction::Skip => return Err(ShareOutcome::Locked(info)),
                LockAction::Wait | LockAction::Break => continue,
            },
            Err(err) => return Err(ShareOutcome::Failed(err.to_string())),
        }
    }
}

pub fn outcome_from(err: AppError) -> ShareOutcome {
    match err {
        AppError::ShareUnreachable(_) => ShareOutcome::Unreachable,
        AppError::ShareHasNewer(_) => ShareOutcome::Newer,
        AppError::EmptyShare => ShareOutcome::Empty,
        AppError::Locked(info) => ShareOutcome::Locked(info),
        AppError::Cancelled => ShareOutcome::Cancelled,
        other => ShareOutcome::Failed(other.to_string()),
    }
}

pub fn init_bare(ctx: &Ctx, share: &str) -> Result<(), AppError> {
    let url = util::to_git_url(share);
    let output = ctx.git.run(
        GitCall::new(["init", "--bare", &url])
            .repo(false)
            .worktree(false)
            .label(share)
            .log(LogMode::Always),
    )?;
    if output.code == 0 {
        Ok(())
    } else {
        Err(classify(share, &output))
    }
}
