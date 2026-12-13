use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitCall, LogMode};
use crate::model::{LockInfo, Presence, Relation};
use crate::services::push;
use crate::services::share_lock;
use crate::services::share_probe::{self, FolderState, can_reach};
use crate::util::{self, share_host, share_ref};

const AUTO_FETCH: Duration = Duration::from_secs(30);

#[derive(Clone, Debug)]
pub struct ShareSnapshot {
    pub url: String,
    pub host: String,
    pub reachable: bool,
    pub presence: Presence,
    pub oid: String,
    pub relation: Option<Relation>,
    pub older_than: Option<String>,
    pub lock: Option<LockInfo>,
    pub summary: String,
    pub author: String,
    #[allow(dead_code)]
    pub when: String,
    #[allow(dead_code)]
    pub ahead: bool,
    #[allow(dead_code)]
    pub behind: bool,
}

#[derive(Clone, Debug)]
pub struct Watch {
    pub incoming: Option<u32>,
    pub outgoing: Option<u32>,
    pub incoming_author: Option<String>,
    pub when: String,
    pub rows: Vec<ShareSnapshot>,
    pub reached_any: bool,
}

pub fn watch(ctx: &Ctx) -> Result<Watch, AppError> {
    let mut rows = Vec::new();
    for share in ctx.read_config().shares {
        if ctx.busy.load(Ordering::SeqCst) {
            break;
        }
        rows.push(read_share(ctx, &share));
    }
    finish(ctx, rows)
}

/// Cùng bảng với `watch`, nhưng lấy commit từ ref đã có trên máy. Dùng ngay sau khi đẩy.
pub fn recall(ctx: &Ctx) -> Result<Watch, AppError> {
    let rows = ctx
        .read_config()
        .shares
        .iter()
        .map(|share| read_cached(ctx, share))
        .collect();
    finish(ctx, rows)
}

fn finish(ctx: &Ctx, rows: Vec<ShareSnapshot>) -> Result<Watch, AppError> {
    let reached: Vec<_> = rows
        .iter()
        .filter(|row| row.relation.is_some_and(|relation| relation.counts()))
        .collect();
    let reached_any = rows.iter().any(|row| row.reachable);
    let (incoming, outgoing, incoming_author) =
        if !reached.is_empty() && git::rev_parse(&ctx.git, git::LOCAL).is_ok() {
            let refs: Vec<String> = reached.iter().map(|row| share_ref(&row.url)).collect();
            let mut incoming_args = refs.clone();
            incoming_args.push("--not".into());
            incoming_args.push(git::LOCAL.into());
            let incoming = git::count_commits(&ctx.git, &incoming_args).unwrap_or(0);
            let mut outgoing = 0u32;
            for row in &reached {
                let count = git::count_commits(
                    &ctx.git,
                    &[git::LOCAL.into(), "--not".into(), share_ref(&row.url)],
                )
                .unwrap_or(0);
                outgoing = outgoing.max(count);
            }
            let author = if incoming > 0 {
                single_author(ctx, &refs)
            } else {
                None
            };
            (Some(incoming), Some(outgoing), author)
        } else {
            (None, None, None)
        };
    Ok(Watch {
        incoming,
        outgoing,
        incoming_author,
        when: util::now_rfc3339(),
        rows,
        reached_any,
    })
}

fn read_share(ctx: &Ctx, share: &str) -> ShareSnapshot {
    let host = share_host(share);
    let lock = share_lock::read(share);
    if !can_reach(share) {
        return blank(share, host, Presence::Unreachable, lock);
    }
    match push::fetch_share_limited(ctx, share, Some(AUTO_FETCH)) {
        Err(AppError::EmptyShare) => from_folder(share, host, lock),
        Err(AppError::ShareUnreachable(_)) => blank(share, host, Presence::Unreachable, lock),
        Err(AppError::Permission(_)) => blank(share, host, Presence::Denied, lock),
        // Hết 30 giây: dùng ref đã có trên máy, không đổi hai con số theo ổ này.
        Err(AppError::Cancelled) => read_cached(ctx, share),
        Err(_) => match share_probe::folder_state(share) {
            FolderState::Missing => blank(share, host, Presence::Missing, lock),
            FolderState::Denied => blank(share, host, Presence::Denied, lock),
            _ => blank(share, host, Presence::Failed, lock),
        },
        Ok(()) => describe(ctx, share, host, lock),
    }
}

fn read_cached(ctx: &Ctx, share: &str) -> ShareSnapshot {
    let host = share_host(share);
    let lock = share_lock::read(share);
    if !can_reach(share) {
        return blank(share, host, Presence::Unreachable, lock);
    }
    match share_probe::folder_state(share) {
        FolderState::Missing => blank(share, host, Presence::Missing, lock),
        FolderState::Denied => blank(share, host, Presence::Denied, lock),
        _ => describe(ctx, share, host, lock),
    }
}

fn describe(ctx: &Ctx, share: &str, host: String, lock: Option<LockInfo>) -> ShareSnapshot {
    let Ok(oid) = git::rev_parse(&ctx.git, &share_ref(share)) else {
        return from_folder(share, host, lock);
    };
    let tip = git::read_log(&ctx.git, &share_ref(share), Some(1), false)
        .ok()
        .and_then(|mut rows| rows.pop());
    if git::rev_parse(&ctx.git, git::LOCAL).is_err() {
        return ShareSnapshot {
            url: share.to_string(),
            host,
            reachable: true,
            presence: Presence::Reachable,
            oid,
            relation: None,
            older_than: None,
            lock,
            summary: tip
                .as_ref()
                .map(|tip| git::subject_of(&tip.message).to_string())
                .unwrap_or_default(),
            author: tip
                .as_ref()
                .map(|tip| tip.author.clone())
                .unwrap_or_default(),
            when: tip
                .as_ref()
                .map(|tip| util::format_local_time(&tip.when))
                .unwrap_or_default(),
            ahead: false,
            behind: false,
        };
    }
    if git::merge_base(&ctx.git, git::LOCAL, &share_ref(share))
        .ok()
        .flatten()
        .is_none()
    {
        return ShareSnapshot {
            url: share.to_string(),
            host,
            reachable: true,
            presence: Presence::Reachable,
            oid,
            relation: Some(Relation::Unrelated),
            older_than: None,
            lock,
            summary: tip
                .as_ref()
                .map(|tip| git::subject_of(&tip.message).to_string())
                .unwrap_or_default(),
            author: tip
                .as_ref()
                .map(|tip| tip.author.clone())
                .unwrap_or_default(),
            when: tip
                .as_ref()
                .map(|tip| util::format_local_time(&tip.when))
                .unwrap_or_default(),
            ahead: false,
            behind: false,
        };
    }
    let (ahead, behind) = match git::rev_parse(&ctx.git, git::LOCAL) {
        Ok(local) if local == oid => (false, false),
        Ok(_) => {
            let ahead = !git::is_ancestor(&ctx.git, &oid, git::LOCAL).unwrap_or(true);
            let behind = !git::is_ancestor(&ctx.git, git::LOCAL, &oid).unwrap_or(true);
            (ahead, behind)
        }
        Err(_) => (false, false),
    };
    let relation = Some(match (ahead, behind) {
        (false, false) => Relation::Match,
        (true, false) => Relation::ShareNewer,
        (false, true) => Relation::LocalNewer,
        (true, true) => Relation::Diverged,
    });
    ShareSnapshot {
        url: share.to_string(),
        host,
        reachable: true,
        presence: Presence::Reachable,
        oid,
        relation,
        older_than: None,
        lock,
        summary: tip
            .as_ref()
            .map(|tip| git::subject_of(&tip.message).to_string())
            .unwrap_or_default(),
        author: tip
            .as_ref()
            .map(|tip| tip.author.clone())
            .unwrap_or_default(),
        when: tip
            .as_ref()
            .map(|tip| util::format_local_time(&tip.when))
            .unwrap_or_default(),
        ahead,
        behind,
    }
}

fn from_folder(share: &str, host: String, lock: Option<LockInfo>) -> ShareSnapshot {
    match share_probe::folder_state(share) {
        FolderState::Missing => blank(share, host, Presence::Missing, lock),
        FolderState::Denied => blank(share, host, Presence::Denied, lock),
        FolderState::Occupied => with_relation(share, host, lock, Relation::Occupied),
        FolderState::Empty | FolderState::Repo => {
            with_relation(share, host, lock, Relation::Empty)
        }
        FolderState::Unknown => blank(share, host, Presence::Failed, lock),
    }
}

fn with_relation(
    share: &str,
    host: String,
    lock: Option<LockInfo>,
    relation: Relation,
) -> ShareSnapshot {
    let mut row = blank(share, host, Presence::Reachable, lock);
    row.relation = Some(relation);
    row
}

fn blank(share: &str, host: String, presence: Presence, lock: Option<LockInfo>) -> ShareSnapshot {
    ShareSnapshot {
        url: share.to_string(),
        host,
        reachable: presence == Presence::Reachable,
        presence,
        oid: String::new(),
        relation: None,
        older_than: None,
        lock,
        summary: String::new(),
        author: String::new(),
        when: String::new(),
        ahead: false,
        behind: false,
    }
}

fn single_author(ctx: &Ctx, refs: &[String]) -> Option<String> {
    if refs.is_empty() {
        return None;
    }
    let mut args = vec!["log".to_string(), "--format=%an".into()];
    args.extend(refs.iter().cloned());
    args.push("--not".into());
    args.push(git::LOCAL.into());
    let output = ctx
        .git
        .run(GitCall::new(args).worktree(false).log(LogMode::Silent))
        .ok()?;
    let mut names: Vec<String> = output
        .stdout_text()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    names.sort();
    names.dedup();
    if names.len() == 1 { names.pop() } else { None }
}
