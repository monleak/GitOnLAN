mod runner;

pub use runner::{GitCall, GitOutput, GitRunner, LogMode};

use crate::error::AppError;
use crate::model::{ConflictKind, FileStatus, RepoInfo};

pub const PULL_STASH_REF: &str = "refs/gitonlan/pull-stash";
/// Commit mà app đang hoàn. `REVERT_HEAD` không khớp ref này là việc của công cụ khác.
pub const REVERT_REF: &str = "refs/gitonlan/revert";
/// Commit trên máy đem so với ổ chung và đẩy lên `refs/heads/main` của ổ.
pub const LOCAL: &str = "HEAD";

pub fn classify(share: &str, output: &GitOutput) -> AppError {
    let text = output.stderr_text().to_lowercase();
    if text.contains("permission denied")
        || text.contains("access denied")
        || text.contains("insufficient permission")
    {
        return AppError::Permission(share.to_string());
    }
    if text.contains("non-fast-forward")
        || text.contains("failed to push some refs")
        || text.contains("[rejected]")
        || text.contains("fetch first")
    {
        return AppError::ShareHasNewer(share.to_string());
    }
    if text.contains("could not resolve hostname")
        || text.contains("no such host")
        || text.contains("timed out")
        || text.contains("could not connect")
        || text.contains("network is unreachable")
    {
        return AppError::ShareUnreachable(share.to_string());
    }
    if text.contains("would be overwritten by checkout")
        || text.contains("local changes")
        || text.contains("your local changes")
    {
        return AppError::BranchDirty;
    }
    if text.contains("already exists") {
        return AppError::BranchExists;
    }
    AppError::Git {
        code: output.code,
        detail: first_line(&output.stderr_text()),
    }
}

fn first_line(text: &str) -> String {
    text.lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .trim()
        .to_string()
}

pub fn has_commit(git: &GitRunner) -> bool {
    git.repo_exists() && ref_ok(git, "HEAD")
}

pub fn repo_info(git: &GitRunner) -> RepoInfo {
    if !git.repo_exists() {
        return RepoInfo::default();
    }
    let has_commit = ref_ok(git, "HEAD");
    let branch = if has_commit {
        git.run(
            GitCall::new(["branch", "--show-current"])
                .worktree(false)
                .log(LogMode::Silent),
        )
        .map(|out| out.stdout_trimmed())
        .unwrap_or_default()
    } else {
        String::new()
    };
    let main_exists = ref_ok(git, "refs/heads/main");
    let pull_stash = ref_ok(git, PULL_STASH_REF);
    // Không đọc được thì coi là việc của công cụ khác: chỉ đọc, không đụng gì.
    let revert = revert_state(git).unwrap_or(Revert::Foreign);
    let foreign = [
        "rebase-merge",
        "rebase-apply",
        "CHERRY_PICK_HEAD",
        "BISECT_LOG",
        "sequencer",
    ]
    .iter()
    .any(|name| git.marker_exists(name))
        || revert == Revert::Foreign;
    let unmerged = if has_commit {
        unmerged_paths(git)
    } else {
        Vec::new()
    };
    let conflict = if git.marker_exists("MERGE_HEAD") {
        Some(ConflictKind::Merge)
    } else if revert == Revert::Own {
        Some(ConflictKind::Revert)
    } else if pull_stash && !unmerged.is_empty() {
        Some(ConflictKind::StashPop)
    } else {
        None
    };
    RepoInfo {
        has_commit,
        missing_main: has_commit && !main_exists && !branch.is_empty(),
        detached: has_commit && branch.is_empty(),
        foreign,
        pull_stash,
        branch,
        conflict_count: unmerged.len(),
        conflict,
    }
}

fn ref_ok(git: &GitRunner, rev: &str) -> bool {
    git.run(
        GitCall::new(["rev-parse", "--verify", "--quiet", rev])
            .worktree(false)
            .log(LogMode::Silent)
            .ok_codes(&[0, 1]),
    )
    .map(|out| out.code == 0)
    .unwrap_or(false)
}

pub fn require_writable(git: &GitRunner) -> Result<(), AppError> {
    if repo_info(git).foreign {
        Err(AppError::ForeignWork)
    } else {
        Ok(())
    }
}

pub fn unmerged_paths(git: &GitRunner) -> Vec<String> {
    try_unmerged(git).unwrap_or_default()
}

fn try_unmerged(git: &GitRunner) -> Result<Vec<String>, AppError> {
    let output = git.run(
        GitCall::new(["diff", "--name-only", "--diff-filter=U", "-z"])
            .log(LogMode::Silent)
            .ok_codes(&[0, 1]),
    )?;
    if output.code > 1 {
        return Err(classify("", &output));
    }
    Ok(split_z(&output.stdout))
}

fn resolve(git: &GitRunner, rev: &str) -> Result<Option<String>, AppError> {
    let output = git.run(
        GitCall::new(["rev-parse", "--verify", "--quiet", rev])
            .worktree(false)
            .log(LogMode::Silent)
            .ok_codes(&[0, 1]),
    )?;
    match output.code {
        0 => Ok(Some(output.stdout_trimmed())),
        1 => Ok(None),
        _ => Err(classify("", &output)),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Revert {
    None,
    Own,
    Foreign,
}

/// Lần hoàn một commit của app không tạo `sequencer`. Có thư mục đó là công cụ khác
/// đang hoàn nhiều commit.
fn revert_state(git: &GitRunner) -> Result<Revert, AppError> {
    if !git.marker_exists("REVERT_HEAD") {
        return Ok(Revert::None);
    }
    if git.marker_exists("sequencer") {
        return Ok(Revert::Foreign);
    }
    let head = resolve(git, "REVERT_HEAD")?;
    let mark = resolve(git, REVERT_REF)?;
    if head.is_some() && head == mark {
        Ok(Revert::Own)
    } else {
        Ok(Revert::Foreign)
    }
}

/// Ghi trước khi chạy `git revert`, để lần hoàn bị ngắt giữa chừng vẫn nhận ra là của app.
pub fn mark_revert(git: &GitRunner, oid: &str) -> Result<(), AppError> {
    let output = git.run(
        GitCall::new(["update-ref", REVERT_REF, oid])
            .worktree(false)
            .log(LogMode::OnError),
    )?;
    if output.code != 0 {
        Err(classify("", &output))
    } else {
        Ok(())
    }
}

/// Bỏ `REVERT_HEAD` nếu đó là lần hoàn của app, rồi bỏ dấu. Phần đã hoàn nằm lại trong
/// index. Không đụng `REVERT_HEAD` và `sequencer` của công cụ khác.
pub fn finish_revert(git: &GitRunner) -> Result<(), AppError> {
    if revert_state(git)? == Revert::Own {
        delete_ref(git, "REVERT_HEAD")?;
    }
    delete_ref(git, REVERT_REF)
}

/// Chạy lúc mở thư mục. Dấu không còn khớp `REVERT_HEAD` thì bỏ dấu. Lần hoàn của app
/// đã hết file trùng thì kết thúc luôn.
pub fn settle_revert(git: &GitRunner) -> Result<(), AppError> {
    if resolve(git, REVERT_REF)?.is_none() {
        return Ok(());
    }
    if revert_state(git)? == Revert::Own && !try_unmerged(git)?.is_empty() {
        return Ok(());
    }
    finish_revert(git)
}

fn delete_ref(git: &GitRunner, name: &str) -> Result<(), AppError> {
    let output = git.run(
        GitCall::new(["update-ref", "-d", name])
            .worktree(false)
            .log(LogMode::OnError)
            .ok_codes(&[0, 1]),
    )?;
    if output.code > 1 {
        Err(classify("", &output))
    } else {
        Ok(())
    }
}

pub fn branch_name(git: &GitRunner) -> String {
    if !git.repo_exists() {
        return String::new();
    }
    git.run(
        GitCall::new(["branch", "--show-current"])
            .worktree(false)
            .log(LogMode::Silent),
    )
    .map(|out| out.stdout_trimmed())
    .unwrap_or_default()
}

pub fn on_branch(git: &GitRunner) -> bool {
    !branch_name(git).is_empty()
}

pub fn rev_parse(git: &GitRunner, rev: &str) -> Result<String, AppError> {
    let output = git.run(
        GitCall::new(["rev-parse", rev])
            .worktree(false)
            .log(LogMode::OnError),
    )?;
    if output.code != 0 {
        return Err(classify("", &output));
    }
    Ok(output.stdout_trimmed())
}

pub fn merge_base(git: &GitRunner, left: &str, right: &str) -> Result<Option<String>, AppError> {
    let output = git.run(
        GitCall::new(["merge-base", left, right])
            .worktree(false)
            .log(LogMode::OnError)
            .ok_codes(&[0, 1]),
    )?;
    if output.code == 0 {
        let oid = output.stdout_trimmed();
        if oid.is_empty() {
            Ok(None)
        } else {
            Ok(Some(oid))
        }
    } else if output.code == 1 {
        Ok(None)
    } else {
        Err(classify("", &output))
    }
}

pub fn pull_stash_index(git: &GitRunner) -> Result<Option<usize>, AppError> {
    if !ref_ok(git, PULL_STASH_REF) {
        return Ok(None);
    }
    let oid = rev_parse(git, PULL_STASH_REF)?;
    let output = git.run(
        GitCall::new(["stash", "list", "--format=%H"])
            .worktree(false)
            .log(LogMode::OnError),
    )?;
    if output.code != 0 {
        return Err(classify("", &output));
    }
    Ok(output
        .stdout_text()
        .lines()
        .position(|line| line.trim() == oid))
}

pub fn clear_pull_stash(git: &GitRunner) -> Result<(), AppError> {
    delete_ref(git, PULL_STASH_REF)
}

pub fn is_ancestor(git: &GitRunner, ancestor: &str, descendant: &str) -> Result<bool, AppError> {
    let output = git.run(
        GitCall::new(["merge-base", "--is-ancestor", ancestor, descendant])
            .worktree(false)
            .log(LogMode::OnError)
            .ok_codes(&[0, 1]),
    )?;
    if output.code == 0 {
        Ok(true)
    } else if output.code == 1 {
        Ok(false)
    } else {
        Err(classify("", &output))
    }
}

pub fn count_commits(git: &GitRunner, args: &[String]) -> Result<u32, AppError> {
    let mut all = vec!["rev-list".to_string(), "--count".to_string()];
    all.extend(args.iter().cloned());
    let output = git.run(GitCall::new(all).worktree(false).log(LogMode::OnError))?;
    if output.code != 0 {
        return Err(classify("", &output));
    }
    Ok(output.stdout_trimmed().parse().unwrap_or(0))
}

#[derive(Clone, Debug)]
pub struct StatusEntry {
    pub x: u8,
    pub y: u8,
    pub path: String,
    #[allow(dead_code)]
    pub orig: Option<String>,
}

impl StatusEntry {
    pub fn status(&self) -> FileStatus {
        if self.x == b'?' || self.y == b'?' || self.x == b'A' || self.y == b'A' {
            FileStatus::Added
        } else if self.x == b'D' || self.y == b'D' {
            FileStatus::Deleted
        } else {
            FileStatus::Modified
        }
    }
}

pub fn status_entries(git: &GitRunner) -> Result<Vec<StatusEntry>, AppError> {
    let output = git.run(
        GitCall::new(["status", "--porcelain", "-z", "--untracked-files=all"])
            .log(LogMode::OnError),
    )?;
    if output.code != 0 {
        return Err(classify("", &output));
    }
    Ok(parse_porcelain_z(&output.stdout))
}

pub fn parse_porcelain_z(bytes: &[u8]) -> Vec<StatusEntry> {
    let parts = split_raw(bytes);
    let mut index = 0;
    let mut out = Vec::new();
    while index < parts.len() {
        let rec = &parts[index];
        if rec.len() < 3 || rec[2] != b' ' {
            index += 1;
            continue;
        }
        let x = rec[0];
        let y = rec[1];
        let path = String::from_utf8_lossy(&rec[3..]).into_owned();
        index += 1;
        let mut orig = None;
        if x == b'R' || x == b'C' || y == b'R' || y == b'C' {
            if index < parts.len() {
                orig = Some(String::from_utf8_lossy(&parts[index]).into_owned());
                index += 1;
            }
        }
        out.push(StatusEntry { x, y, path, orig });
    }
    out
}

#[derive(Clone, Debug)]
pub struct NameStatus {
    pub status: FileStatus,
    pub path: String,
    #[allow(dead_code)]
    pub score: String,
}

pub fn parse_name_status_z(bytes: &[u8]) -> Vec<NameStatus> {
    let parts = split_raw(bytes);
    let mut index = 0;
    let mut out = Vec::new();
    while index < parts.len() {
        let code = String::from_utf8_lossy(&parts[index]).into_owned();
        index += 1;
        if code.is_empty() || index >= parts.len() {
            continue;
        }
        let letter = code.as_bytes().first().copied().unwrap_or(b'M');
        if letter == b'R' || letter == b'C' {
            if index + 1 >= parts.len() {
                break;
            }
            let _old = String::from_utf8_lossy(&parts[index]).into_owned();
            index += 1;
            let path = String::from_utf8_lossy(&parts[index]).into_owned();
            index += 1;
            out.push(NameStatus {
                status: FileStatus::Modified,
                path,
                score: code,
            });
        } else {
            let path = String::from_utf8_lossy(&parts[index]).into_owned();
            index += 1;
            let status = match letter {
                b'A' => FileStatus::Added,
                b'D' => FileStatus::Deleted,
                _ => FileStatus::Modified,
            };
            out.push(NameStatus {
                status,
                path,
                score: code,
            });
        }
    }
    out
}

pub fn split_z(bytes: &[u8]) -> Vec<String> {
    split_raw(bytes)
        .into_iter()
        .map(|part| String::from_utf8_lossy(&part).into_owned())
        .filter(|part| !part.is_empty())
        .collect()
}

fn split_raw(bytes: &[u8]) -> Vec<Vec<u8>> {
    bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| part.to_vec())
        .collect()
}

pub fn author_config(call: GitCall, author: &str) -> GitCall {
    call.config("user.name", author)
        .config("user.email", "local@gitonlan")
}

#[derive(Clone, Debug)]
pub struct LogCommit {
    pub oid: String,
    pub author: String,
    pub when: String,
    pub parents: Vec<String>,
    pub message: String,
}

pub fn read_log(
    git: &GitRunner,
    range: &str,
    limit: Option<u32>,
    reverse: bool,
) -> Result<Vec<LogCommit>, AppError> {
    let mut args = vec![
        "log".to_string(),
        "--format=%H%x1f%an%x1f%cI%x1f%P%x1f%B%x1e".to_string(),
    ];
    if reverse {
        args.push("--reverse".into());
    }
    if let Some(limit) = limit {
        args.push(format!("-n{limit}"));
    }
    if !range.is_empty() {
        args.push(range.to_string());
    }
    let output = git.run(GitCall::new(args).worktree(false).log(LogMode::OnError))?;
    if output.code != 0 {
        return Err(classify("", &output));
    }
    Ok(parse_log(&output.stdout_text()))
}

pub fn parse_log(text: &str) -> Vec<LogCommit> {
    text.split('\u{1e}')
        .filter(|record| !record.trim().is_empty())
        .filter_map(|record| {
            let mut fields = record.trim_start_matches(['\r', '\n']).splitn(5, '\u{1f}');
            let oid = fields.next()?.trim().to_string();
            if oid.is_empty() {
                return None;
            }
            let author = fields.next().unwrap_or("").trim().to_string();
            let when = fields.next().unwrap_or("").trim().to_string();
            let parents = fields
                .next()
                .unwrap_or("")
                .split_whitespace()
                .map(|s| s.to_string())
                .collect();
            let message = fields
                .next()
                .unwrap_or("")
                .trim_matches(['\r', '\n'])
                .to_string();
            Some(LogCommit {
                oid,
                author,
                when,
                parents,
                message,
            })
        })
        .collect()
}

pub fn subject_of(message: &str) -> &str {
    message
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
}
