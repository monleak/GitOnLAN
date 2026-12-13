use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitCall, LogCommit, LogMode, author_config, classify};
use crate::l10n::Strings;
use crate::model::{ConflictKind, FileStatus, LockAction, LockInfo, Side};
use crate::services::conflict::{self, ConflictFile};
use crate::services::push::{self, PushReport};
use crate::services::share_probe::can_reach;
use crate::util::{self, share_ref};

#[derive(Clone, Debug)]
pub struct PreviewFile {
    pub path: String,
    pub status: FileStatus,
    #[allow(dead_code)]
    pub binary: bool,
    pub committed_by_us: bool,
    pub will_conflict: bool,
    pub dirty: bool,
    pub move_aside: bool,
}

#[derive(Clone, Debug)]
pub struct PullPreview {
    pub share: String,
    pub oid: String,
    pub commits: Vec<LogCommit>,
    pub files: Vec<PreviewFile>,
    pub unpushed: u32,
    pub dirty: bool,
}

pub struct PullOutcome {
    pub paused: bool,
    pub push: Option<PushReport>,
}

pub struct PullSource {
    pub url: String,
    pub host: String,
    pub suggested: bool,
    pub summary: String,
    pub author: String,
    pub when: String,
}

pub fn preview_next(ctx: &Ctx) -> Result<Option<PullPreview>, AppError> {
    let shares = shares_ahead(ctx)?;
    if shares.is_empty() {
        return Ok(None);
    }
    if let Some(best) = newest_of(ctx, &shares)? {
        return Ok(Some(build_preview(ctx, &best)?));
    }
    Ok(Some(build_preview(ctx, &shares[0])?))
}

pub fn preview_share(ctx: &Ctx, share: &str) -> Result<PullPreview, AppError> {
    push::fetch_share(ctx, share)?;
    build_preview(ctx, share)
}

pub fn apply(
    ctx: &Ctx,
    preview: &PullPreview,
    resolve: &dyn Fn(ConflictKind, &[ConflictFile]) -> Option<Vec<(String, Side)>>,
    choice: &dyn Fn(&str, &LockInfo) -> LockAction,
) -> Result<PullOutcome, AppError> {
    let author = ctx.author();
    if author.trim().is_empty() {
        return Err(AppError::NoAuthor);
    }
    git::require_writable(&ctx.git)?;
    if !git::on_branch(&ctx.git) {
        return Err(AppError::NotOnMain);
    }
    if ctx.git.marker_exists("MERGE_HEAD") || stash_exists(ctx) {
        return resume(ctx, resolve, choice, &author);
    }
    push::fetch_share(ctx, &preview.share)?;
    let oid = git::rev_parse(&ctx.git, &share_ref(&preview.share))?;
    if oid != preview.oid {
        return Err(AppError::StalePreview);
    }
    check_held_before_pull(ctx, preview)?;
    move_collisions(ctx, preview)?;
    let dirty = stash_overlaps(ctx, preview)?;
    if !dirty.is_empty() {
        stash_paths(ctx, &dirty)?;
    }
    let reference = share_ref(&preview.share);
    if git::is_ancestor(&ctx.git, git::LOCAL, &reference)? {
        let output = ctx.git.run(author_config(
            GitCall::new(["merge", "--ff-only", &reference]).log(LogMode::Always),
            &author,
        ))?;
        if output.code != 0 {
            return Err(classify(&preview.share, &output));
        }
    } else {
        let message = Strings::load(ctx.language()).get("msg.merge_share");
        let output = ctx.git.run(author_config(
            GitCall::new(["merge", "-m", &message, &reference])
                .log(LogMode::Always)
                .ok_codes(&[0, 1]),
            &author,
        ))?;
        if output.code != 0 && !ctx.git.marker_exists("MERGE_HEAD") {
            return Err(classify(&preview.share, &output));
        }
        if !resolve_all(ctx, ConflictKind::Merge, resolve)? {
            return Ok(PullOutcome {
                paused: true,
                push: None,
            });
        }
        conflict::finish(ctx, ConflictKind::Merge, &author)?;
    }
    if stash_exists(ctx) {
        if !pop_stash(ctx, resolve)? {
            return Ok(PullOutcome {
                paused: true,
                push: None,
            });
        }
    }
    let push = push::push_all(ctx, choice).ok();
    Ok(PullOutcome {
        paused: false,
        push,
    })
}

fn resume(
    ctx: &Ctx,
    resolve: &dyn Fn(ConflictKind, &[ConflictFile]) -> Option<Vec<(String, Side)>>,
    choice: &dyn Fn(&str, &LockInfo) -> LockAction,
    author: &str,
) -> Result<PullOutcome, AppError> {
    if ctx.git.marker_exists("MERGE_HEAD") {
        if !resolve_all(ctx, ConflictKind::Merge, resolve)? {
            return Ok(PullOutcome {
                paused: true,
                push: None,
            });
        }
        conflict::finish(ctx, ConflictKind::Merge, author)?;
    }
    if stash_exists(ctx) {
        if git::unmerged_paths(&ctx.git).is_empty() {
            if !pop_stash(ctx, resolve)? {
                return Ok(PullOutcome {
                    paused: true,
                    push: None,
                });
            }
        } else if !resolve_all(ctx, ConflictKind::StashPop, resolve)? {
            return Ok(PullOutcome {
                paused: true,
                push: None,
            });
        } else {
            conflict::finish(ctx, ConflictKind::StashPop, author)?;
        }
    }
    let push = push::push_all(ctx, choice).ok();
    Ok(PullOutcome {
        paused: false,
        push,
    })
}

fn resolve_all(
    ctx: &Ctx,
    kind: ConflictKind,
    resolve: &dyn Fn(ConflictKind, &[ConflictFile]) -> Option<Vec<(String, Side)>>,
) -> Result<bool, AppError> {
    loop {
        let files = conflict::list_files(ctx)?;
        if files.is_empty() {
            return Ok(true);
        }
        let Some(choices) = resolve(kind, &files) else {
            return Ok(false);
        };
        conflict::apply_choices(ctx, &choices, kind)?;
    }
}

fn pop_stash(
    ctx: &Ctx,
    resolve: &dyn Fn(ConflictKind, &[ConflictFile]) -> Option<Vec<(String, Side)>>,
) -> Result<bool, AppError> {
    let Some(index) = git::pull_stash_index(&ctx.git)? else {
        git::clear_pull_stash(&ctx.git)?;
        return Ok(true);
    };
    let spec = format!("stash@{{{index}}}");
    let output = ctx.git.run(
        GitCall::new(["stash", "pop", &spec])
            .log(LogMode::Always)
            .ok_codes(&[0, 1]),
    )?;
    if output.code > 1 && git::unmerged_paths(&ctx.git).is_empty() {
        return Err(classify("", &output));
    }
    if !git::unmerged_paths(&ctx.git).is_empty() {
        if !resolve_all(ctx, ConflictKind::StashPop, resolve)? {
            return Ok(false);
        }
        conflict::finish(ctx, ConflictKind::StashPop, &ctx.author())?;
        return Ok(true);
    }
    git::clear_pull_stash(&ctx.git)?;
    Ok(true)
}

fn check_held_before_pull(ctx: &Ctx, preview: &PullPreview) -> Result<(), AppError> {
    let Some(project) = ctx.project_path() else {
        return Ok(());
    };
    let mut check = Vec::new();
    for file in &preview.files {
        // File mới trên ổ mà máy chưa có thì chưa có trên đĩa để kiểm.
        if file.move_aside
            || file.status == FileStatus::Modified
            || file.status == FileStatus::Deleted
            || file.dirty
        {
            check.push(file.path.clone());
        }
    }
    util::require_writable_files(&project, &check)
}

fn move_collisions(ctx: &Ctx, preview: &PullPreview) -> Result<(), AppError> {
    let Some(project) = ctx.project_path() else {
        return Ok(());
    };
    for file in preview.files.iter().filter(|file| file.move_aside) {
        let src = util::project_join(&project, &file.path);
        if src.exists() {
            let dest = util::aside_path(&ctx.paths, &file.path);
            util::move_tree_file(&src, &dest)?;
        }
    }
    Ok(())
}

fn stash_overlaps(ctx: &Ctx, preview: &PullPreview) -> Result<Vec<String>, AppError> {
    let dirty = crate::services::working_files::tracked_dirty(ctx)?;
    let changing: std::collections::HashSet<_> =
        preview.files.iter().map(|file| file.path.clone()).collect();
    Ok(dirty
        .into_iter()
        .filter(|path| changing.contains(path))
        .collect())
}

fn stash_paths(ctx: &Ctx, paths: &[String]) -> Result<(), AppError> {
    let mut args = vec![
        "stash".to_string(),
        "push".into(),
        "-m".into(),
        "gitonlan".into(),
        "--".into(),
    ];
    args.extend(paths.iter().cloned());
    let output = ctx
        .git
        .run(GitCall::new(args).literal().log(LogMode::Always))?;
    if output.code != 0 {
        return Err(classify("", &output));
    }
    let marked = ctx.git.run(
        GitCall::new(["update-ref", git::PULL_STASH_REF, "refs/stash"])
            .worktree(false)
            .log(LogMode::Always),
    )?;
    if marked.code == 0 {
        Ok(())
    } else {
        Err(classify("", &marked))
    }
}

fn stash_exists(ctx: &Ctx) -> bool {
    git::repo_info(&ctx.git).pull_stash
}

pub fn shares_ahead(ctx: &Ctx) -> Result<Vec<String>, AppError> {
    let mut ahead = Vec::new();
    for share in ctx.read_config().shares {
        if !can_reach(&share) {
            continue;
        }
        if push::fetch_share(ctx, &share).is_err() {
            continue;
        }
        let reference = share_ref(&share);
        let Ok(remote) = git::rev_parse(&ctx.git, &reference) else {
            continue;
        };
        if git::rev_parse(&ctx.git, git::LOCAL).is_err() {
            continue;
        }
        if git::merge_base(&ctx.git, git::LOCAL, &reference)?.is_none() {
            continue;
        }
        if remote != git::rev_parse(&ctx.git, git::LOCAL)?
            && !git::is_ancestor(&ctx.git, &remote, git::LOCAL)?
        {
            ahead.push(share);
        }
    }
    Ok(ahead)
}

pub fn sources(ctx: &Ctx) -> Result<Vec<PullSource>, AppError> {
    let shares = shares_ahead(ctx)?;
    let best = newest_of(ctx, &shares)?;
    let mut out = Vec::new();
    for share in shares {
        let tip = git::read_log(&ctx.git, &share_ref(&share), Some(1), false)
            .ok()
            .and_then(|mut rows| rows.pop());
        out.push(PullSource {
            suggested: best.as_deref() == Some(share.as_str()),
            host: util::share_host(&share),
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
            url: share,
        });
    }
    Ok(out)
}

fn newest_of(ctx: &Ctx, shares: &[String]) -> Result<Option<String>, AppError> {
    for candidate in shares {
        let reference = share_ref(candidate);
        let mut contains_all = true;
        for other in shares {
            if util::share_id(other) == util::share_id(candidate) {
                continue;
            }
            let other_ref = share_ref(other);
            if !git::is_ancestor(&ctx.git, &other_ref, &reference)? {
                contains_all = false;
                break;
            }
        }
        if contains_all {
            return Ok(Some(candidate.clone()));
        }
    }
    Ok(None)
}

fn build_preview(ctx: &Ctx, share: &str) -> Result<PullPreview, AppError> {
    let reference = share_ref(share);
    let oid = git::rev_parse(&ctx.git, &reference)?;
    let range = format!("{}..{reference}", git::LOCAL);
    let commits = git::read_log(&ctx.git, &range, None, true)?;
    let diff = ctx.git.run(
        GitCall::new([
            "diff",
            "--name-status",
            "-z",
            &format!("{}...{reference}", git::LOCAL),
        ])
        .log(LogMode::OnError)
        .ok_codes(&[0, 1]),
    )?;
    let names = git::parse_name_status_z(&diff.stdout);
    let binary = binary_paths(ctx, &format!("{}...{reference}", git::LOCAL))?;
    let ours = our_paths(ctx, &reference)?;
    let conflicts = conflict_paths(ctx, &reference)?;
    let status = git::status_entries(&ctx.git).unwrap_or_default();
    let dirty_paths: Vec<String> = status
        .iter()
        .map(|entry| util::rel_slash(&entry.path))
        .collect();
    let untracked: Vec<String> = status
        .iter()
        .filter(|entry| entry.x == b'?' || entry.y == b'?')
        .map(|entry| util::rel_slash(&entry.path))
        .collect();
    let mut files = Vec::new();
    for item in names {
        let path = util::rel_slash(&item.path);
        let move_aside = item.status == FileStatus::Added
            && untracked.iter().any(|have| util::same_rel(have, &path));
        let dirty = !move_aside && dirty_paths.iter().any(|have| util::same_rel(have, &path));
        files.push(PreviewFile {
            committed_by_us: ours.iter().any(|have| util::same_rel(have, &path)),
            will_conflict: conflicts.iter().any(|have| util::same_rel(have, &path)),
            binary: binary.iter().any(|have| util::same_rel(have, &path)),
            status: item.status,
            dirty,
            move_aside,
            path,
        });
    }
    let unpushed = git::count_commits(
        &ctx.git,
        &[git::LOCAL.into(), "--not".into(), reference.clone()],
    )?;
    Ok(PullPreview {
        share: share.to_string(),
        oid,
        commits,
        dirty: !dirty_paths.is_empty(),
        unpushed,
        files,
    })
}

fn our_paths(ctx: &Ctx, reference: &str) -> Result<Vec<String>, AppError> {
    let base = ctx.git.run(
        GitCall::new(["merge-base", git::LOCAL, reference])
            .worktree(false)
            .log(LogMode::OnError)
            .ok_codes(&[0, 1]),
    )?;
    if base.code != 0 {
        return Ok(Vec::new());
    }
    let oid = base.stdout_trimmed();
    let output = ctx.git.run(
        GitCall::new(["diff", "--name-only", "-z", &oid, git::LOCAL])
            .log(LogMode::OnError)
            .ok_codes(&[0, 1]),
    )?;
    Ok(git::split_z(&output.stdout)
        .into_iter()
        .map(|path| util::rel_slash(&path))
        .collect())
}

fn conflict_paths(ctx: &Ctx, reference: &str) -> Result<Vec<String>, AppError> {
    let output = ctx.git.run(
        GitCall::new([
            "merge-tree",
            "--write-tree",
            "--name-only",
            "--no-messages",
            "-z",
            git::LOCAL,
            reference,
        ])
        .worktree(false)
        .log(LogMode::OnError)
        .ok_codes(&[0, 1]),
    )?;
    if output.code > 1 {
        return Err(classify("", &output));
    }
    Ok(git::split_z(&output.stdout)
        .into_iter()
        .filter(|token| token.len() != 40 || !token.chars().all(|ch| ch.is_ascii_hexdigit()))
        .map(|path| util::rel_slash(&path))
        .collect())
}

fn binary_paths(ctx: &Ctx, range: &str) -> Result<Vec<String>, AppError> {
    let output = ctx.git.run(
        GitCall::new(["diff", "--numstat", "-z", range])
            .log(LogMode::Silent)
            .ok_codes(&[0, 1]),
    )?;
    let mut paths = Vec::new();
    for row in output.stdout_text().split('\0') {
        if let Some(rest) = row.strip_prefix("-\t-\t") {
            paths.push(util::rel_slash(rest));
        }
    }
    Ok(paths)
}

pub fn preview_diff(
    ctx: &Ctx,
    preview: &PullPreview,
    path: &str,
) -> Result<crate::model::DiffText, AppError> {
    let reference = share_ref(&preview.share);
    let range = format!("main...{reference}");
    crate::services::working_files::load_diff(
        ctx,
        vec![
            "diff".into(),
            "-U3".into(),
            range,
            "--".into(),
            util::rel_slash(path),
        ],
    )
}
