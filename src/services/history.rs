use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitCall, LogMode, classify};
use crate::model::{ConflictKind, DiffText, FileStatus, Side, WorkFile};
use crate::services::conflict::{self, ConflictFile};
use crate::services::working_files;
use crate::util::{self, share_ref};

#[derive(Clone, Debug)]
pub struct HistoryRow {
    pub oid: String,
    pub subject: String,
    pub author: String,
    pub when: String,
    pub shares: String,
    pub message: String,
    pub parents: Vec<String>,
    pub branches: Vec<String>,
}

impl HistoryRow {
    pub fn is_merge(&self) -> bool {
        self.parents.len() > 1
    }

    pub fn title(&self) -> String {
        if self.branches.is_empty() {
            self.subject.clone()
        } else {
            format!("{}  {}", self.branches.join(", "), self.subject)
        }
    }
}

pub fn short_oid(oid: &str) -> String {
    oid.chars().take(7).collect()
}

pub fn list_meta(row: &HistoryRow) -> String {
    let mut parts = Vec::new();
    if !row.author.is_empty() {
        parts.push(row.author.clone());
    }
    if !row.when.is_empty() {
        parts.push(row.when.clone());
    }
    if !row.oid.is_empty() {
        parts.push(short_oid(&row.oid));
    }
    if !row.shares.is_empty() {
        parts.push(row.shares.clone());
    }
    parts.join(" · ")
}

pub fn detail_text(row: &HistoryRow) -> String {
    let meta = list_meta(row);
    let body = row.message.trim_end_matches(['\r', '\n']);
    if body.is_empty() {
        meta
    } else if meta.is_empty() {
        body.to_string()
    } else {
        format!("{body}\n\n{meta}")
    }
}

pub fn list(ctx: &Ctx, share_oids: &[(String, String)]) -> Result<Vec<HistoryRow>, AppError> {
    list_range(ctx, "", share_oids)
}

/// `range` rỗng là nhánh đang đứng. Ref của một ổ là lịch sử `main` đã đọc về máy.
pub fn list_range(
    ctx: &Ctx,
    range: &str,
    share_oids: &[(String, String)],
) -> Result<Vec<HistoryRow>, AppError> {
    let commits = git::read_log(&ctx.git, range, Some(2000), false)?;
    let branches = branch_tips(ctx)?;
    let mut rows = Vec::new();
    for commit in commits {
        let subject = git::subject_of(&commit.message).to_string();
        let pointing: Vec<String> = branches
            .iter()
            .filter(|(_, oid)| *oid == commit.oid)
            .map(|(name, _)| name.clone())
            .collect();
        let share_names: Vec<String> = share_oids
            .iter()
            .filter(|(_, oid)| *oid == commit.oid)
            .map(|(host, _)| host.clone())
            .collect();
        rows.push(HistoryRow {
            oid: commit.oid,
            subject,
            author: commit.author,
            when: util::format_local_time(&commit.when),
            shares: share_names.join(", "),
            message: commit.message,
            parents: commit.parents,
            branches: pointing,
        });
    }
    Ok(rows)
}

pub fn files(ctx: &Ctx, oid: &str) -> Result<Vec<WorkFile>, AppError> {
    // So với parent đầu (`^1`): commit thường và commit gộp đều liệt kê mọi file lệch,
    // kể cả file Git đã gộp sẵn — không dùng combined diff (chỉ nghiêng về file trùng).
    let parent = first_parent(ctx, oid)?;
    let output = if let Some(parent_oid) = parent {
        ctx.git.run(
            GitCall::new(["diff", "--name-status", "-z", &parent_oid, oid])
                .log(LogMode::OnError)
                .ok_codes(&[0, 1]),
        )?
    } else {
        ctx.git.run(
            GitCall::new([
                "diff-tree",
                "--root",
                "--no-commit-id",
                "--name-status",
                "-r",
                "-z",
                oid,
            ])
            .worktree(false)
            .log(LogMode::OnError)
            .ok_codes(&[0, 1]),
        )?
    };
    if output.code > 1 {
        return Err(classify("", &output));
    }
    let mut files: Vec<WorkFile> = git::parse_name_status_z(&output.stdout)
        .into_iter()
        .map(|item| WorkFile {
            path: util::rel_slash(&item.path),
            status: item.status,
        })
        .collect();
    files.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()));
    Ok(files)
}

pub fn diff(ctx: &Ctx, oid: &str, path: &str, status: FileStatus) -> Result<DiffText, AppError> {
    let _ = status;
    let parent = first_parent(ctx, oid)?;
    let rel = util::rel_slash(path);
    if let Some(parent_oid) = parent {
        working_files::load_diff(
            ctx,
            vec![
                "diff".into(),
                "-U3".into(),
                parent_oid,
                oid.into(),
                "--".into(),
                rel,
            ],
        )
    } else {
        working_files::load_diff(
            ctx,
            vec![
                "show".into(),
                "--format=".into(),
                "-U3".into(),
                oid.into(),
                "--".into(),
                rel,
            ],
        )
    }
}

fn first_parent(ctx: &Ctx, oid: &str) -> Result<Option<String>, AppError> {
    let output = ctx.git.run(
        GitCall::new(["rev-parse", "--verify", &format!("{oid}^1")])
            .worktree(false)
            .log(LogMode::Silent)
            .ok_codes(&[0, 1]),
    )?;
    if output.code == 0 {
        Ok(Some(output.stdout_trimmed()))
    } else {
        Ok(None)
    }
}

pub fn start_revert(
    ctx: &Ctx,
    oid: &str,
    resolve: &dyn Fn(ConflictKind, &[ConflictFile]) -> Option<Vec<(String, Side)>>,
) -> Result<String, AppError> {
    let info = git::repo_info(&ctx.git);
    if info.foreign {
        return Err(AppError::ForeignWork);
    }
    // Lần hoàn trước còn file trùng thì chưa bắt đầu lần mới, để dấu của nó không bị đè.
    if info.conflict.is_some() {
        return Err(AppError::Conflict);
    }
    let commit = git::read_log(&ctx.git, oid, Some(1), false)?
        .into_iter()
        .next()
        .ok_or_else(|| AppError::Message("missing".into()))?;
    if commit.parents.len() > 1 {
        return Err(AppError::Message("merge".into()));
    }
    git::mark_revert(&ctx.git, &commit.oid)?;
    let output = match ctx.git.run(
        GitCall::new(["revert", "--no-commit", oid])
            .log(LogMode::Always)
            .ok_codes(&[0, 1]),
    ) {
        Ok(output) => output,
        Err(err) => {
            let _ = git::finish_revert(&ctx.git);
            return Err(err);
        }
    };
    if output.code > 1 && git::unmerged_paths(&ctx.git).is_empty() {
        let _ = git::finish_revert(&ctx.git);
        return Err(classify("", &output));
    }
    loop {
        let files = conflict::list_files(ctx)?;
        if files.is_empty() {
            break;
        }
        let Some(choices) = resolve(ConflictKind::Revert, &files) else {
            return Err(AppError::Conflict);
        };
        conflict::apply_choices(ctx, &choices, ConflictKind::Revert)?;
    }
    conflict::finish(ctx, ConflictKind::Revert, &ctx.author())?;
    Ok(git::subject_of(&commit.message).to_string())
}

pub fn share_tips(ctx: &Ctx) -> Vec<(String, String)> {
    ctx.read_config()
        .shares
        .into_iter()
        .filter_map(|share| {
            let oid = git::rev_parse(&ctx.git, &share_ref(&share)).ok()?;
            let host = util::share_host(&share);
            Some((host, oid))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> HistoryRow {
        HistoryRow {
            oid: "8ce8260abc".into(),
            subject: "[Sửa lỗi] Sửa nút lưu".into(),
            author: "Nguyễn Văn A".into(),
            when: "10/12 20:25".into(),
            shares: "MAY-1".into(),
            message: "[Sửa lỗi] Sửa nút lưu\n\nPhần: Đơn hàng".into(),
            parents: vec!["aaa".into()],
            branches: vec!["main".into()],
        }
    }

    #[test]
    fn detail_keeps_the_stored_message_and_adds_who_when_hash_share() {
        let text = detail_text(&row());
        assert!(text.starts_with("[Sửa lỗi] Sửa nút lưu\n\nPhần: Đơn hàng\n\n"));
        assert!(text.ends_with("Nguyễn Văn A · 10/12 20:25 · 8ce8260 · MAY-1"));
        assert_eq!(row().title(), "main  [Sửa lỗi] Sửa nút lưu");
    }
}

fn branch_tips(ctx: &Ctx) -> Result<Vec<(String, String)>, AppError> {
    let output = ctx.git.run(
        GitCall::new([
            "for-each-ref",
            "--format=%(refname:short) %(objectname)",
            "refs/heads",
        ])
        .worktree(false)
        .log(LogMode::Silent),
    )?;
    if output.code != 0 {
        return Err(classify("", &output));
    }
    Ok(output
        .stdout_text()
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let name = parts.next()?.to_string();
            let oid = parts.next()?.to_string();
            Some((name, oid))
        })
        .collect())
}
