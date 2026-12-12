use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitCall, LogMode, classify};
use crate::model::{DiffKind, DiffLine, DiffText, FileStatus, WorkFile};
use crate::services::project::is_local_only;
use crate::util::{self, project_join};

pub fn list(ctx: &Ctx) -> Result<Vec<WorkFile>, AppError> {
    let local_only = ctx.read_config().local_only;
    let mut files: Vec<WorkFile> = git::status_entries(&ctx.git)?
        .into_iter()
        .filter(|entry| !is_gitonlan(&entry.path))
        .map(|entry| WorkFile {
            local_only: is_local_only(&local_only, &entry.path),
            status: entry.status(),
            path: util::rel_slash(&entry.path),
        })
        .collect();
    files.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()));
    Ok(files)
}

pub fn discard(ctx: &Ctx, path: &str) -> Result<(), AppError> {
    git::require_writable(&ctx.git)?;
    let project = ctx
        .project_path()
        .ok_or(AppError::Message("project".into()))?;
    let rel = util::rel_slash(path);
    let entries = git::status_entries(&ctx.git)?;
    let Some(entry) = entries
        .iter()
        .find(|entry| util::same_rel(&entry.path, &rel))
    else {
        return Ok(());
    };
    let src = project_join(&project, &rel);
    if entry.x == b'?' || entry.y == b'?' {
        if src.exists() {
            let dest = util::aside_path(&ctx.paths, &rel);
            util::move_tree_file(&src, &dest)?;
        }
        return Ok(());
    }
    if src.exists() {
        let dest = util::aside_path(&ctx.paths, &rel);
        util::copy_file_to(&src, &dest)?;
    }
    let output = ctx.git.run(
        GitCall::new(["checkout", "HEAD", "--", &rel])
            .literal()
            .log(LogMode::Always),
    )?;
    if output.code == 0 {
        Ok(())
    } else {
        Err(classify("", &output))
    }
}

pub fn diff_work(ctx: &Ctx, path: &str, status: FileStatus) -> Result<DiffText, AppError> {
    let rel = util::rel_slash(path);
    if status == FileStatus::Added {
        if let Some(project) = ctx.project_path() {
            let full = project_join(&project, &rel);
            if full.is_file() {
                let bytes = std::fs::read(&full).unwrap_or_default();
                if util::looks_binary(&bytes) {
                    return Ok(binary_diff());
                }
                let text = util::decode_source(&bytes);
                let lines = text
                    .lines()
                    .enumerate()
                    .map(|(index, line)| DiffLine {
                        kind: DiffKind::Add,
                        text: line.to_string(),
                        old_no: None,
                        new_no: Some((index as u32).saturating_add(1)),
                    })
                    .collect();
                return Ok(text_diff(lines));
            }
        }
    }
    load_diff(
        ctx,
        vec!["diff".into(), "-U3".into(), "HEAD".into(), "--".into(), rel],
    )
}

pub fn load_diff(ctx: &Ctx, args: Vec<String>) -> Result<DiffText, AppError> {
    let output = ctx.git.run(
        GitCall::new(args)
            .literal()
            .log(LogMode::OnError)
            .ok_codes(&[0, 1]),
    )?;
    if output.code > 1 {
        return Err(classify("", &output));
    }
    let raw = output.stdout_text();
    if raw.lines().any(|line| line.starts_with("Binary files ")) {
        return Ok(binary_diff());
    }
    let decoded = util::decode_source(&output.stdout);
    Ok(text_diff(util::present_lines(&decoded)))
}

fn binary_diff() -> DiffText {
    DiffText {
        binary: true,
        text: String::new(),
        hidden_lines: 0,
        lines: Vec::new(),
    }
}

fn text_diff(lines: Vec<DiffLine>) -> DiffText {
    let (text, lines, hidden) = util::finish_diff(lines);
    DiffText {
        binary: false,
        text,
        hidden_lines: hidden,
        lines,
    }
}

pub fn tracked_dirty(ctx: &Ctx) -> Result<Vec<String>, AppError> {
    Ok(git::status_entries(&ctx.git)?
        .into_iter()
        .filter(|entry| entry.x != b'?' && entry.y != b'?')
        .map(|entry| util::rel_slash(&entry.path))
        .collect())
}

fn is_gitonlan(path: &str) -> bool {
    let rel = util::rel_slash(path).to_ascii_lowercase();
    rel == ".gitonlan" || rel.starts_with(".gitonlan/")
}
