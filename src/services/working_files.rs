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

pub fn stop_sending(ctx: &Ctx, raw: &str) -> Result<(), AppError> {
    git::require_writable(&ctx.git)?;
    let project = project_of(ctx)?;
    let rel = resolve_rel(&project, raw)?;
    if protected(&rel) {
        return Err(AppError::StopProtected);
    }
    let full = project_join(&project, &rel);
    let tracked = tracked_under(ctx, &rel)?;
    if !full.exists() && tracked.is_empty() {
        return Err(AppError::StopMissing);
    }
    let removed = ctx.git.run(
        GitCall::new(["rm", "-r", "--cached", "--ignore-unmatch", "--", &rel])
            .literal()
            .log(LogMode::Always),
    )?;
    if removed.code != 0 {
        return Err(classify("", &removed));
    }
    if !ignore_covers(&read_ignore(&project), &rel) {
        let rule = ignore_rule(
            &rel,
            full.is_dir() || tracked.iter().any(|path| path != &rel),
        );
        write_ignore(&project, &ensure_ignore_rule(&read_ignore(&project), &rule))?;
    }
    Ok(())
}

pub fn send_path_again(ctx: &Ctx, raw: &str) -> Result<(), AppError> {
    git::require_writable(&ctx.git)?;
    let project = project_of(ctx)?;
    let rel = resolve_rel(&project, raw)?;
    if protected(&rel) {
        return Err(AppError::StopProtected);
    }
    let full = project_join(&project, &rel);
    let tracked = tracked_under(ctx, &rel)?;
    let before = path_status(ctx, &rel)?;
    let ignore = read_ignore(&project);
    let rule = ignore_rule(&rel, full.is_dir());
    if !exact_rule(&ignore, &rule) {
        if let Some(parent) = covering_line(&ignore, &rel) {
            return Err(AppError::StopCovered(parent));
        }
        if tracked.is_empty() && !full.exists() {
            return Err(AppError::StopMissing);
        }
        if !tracked.is_empty() && before.is_empty() {
            return Err(AppError::StopTracked);
        }
    }
    write_ignore(&project, &without_rule(&ignore, &rule))?;
    let added = ctx.git.run(
        GitCall::new(["add", "-A", "--", &rel])
            .literal()
            .log(LogMode::Always),
    )?;
    if added.code != 0 {
        return Err(classify("", &added));
    }
    Ok(())
}

pub fn relative_project(ctx: &Ctx, picked: &std::path::Path) -> Result<String, AppError> {
    let project = project_of(ctx)?;
    resolve_rel(&project, &picked.to_string_lossy())
}

fn project_of(ctx: &Ctx) -> Result<std::path::PathBuf, AppError> {
    ctx.project_path()
        .ok_or_else(|| AppError::Message("project".into()))
}

fn resolve_rel(project: &std::path::Path, raw: &str) -> Result<String, AppError> {
    let raw = raw.trim().trim_matches('"').trim();
    if raw.is_empty() {
        return Err(AppError::StopMissing);
    }
    let input = std::path::PathBuf::from(raw);
    let absolute = input.is_absolute();
    let full = if absolute {
        input
    } else {
        project_join(project, &raw.replace('\\', "/"))
    };
    if let (Ok(root), Ok(canon)) = (project.canonicalize(), full.canonicalize()) {
        let rel = canon
            .strip_prefix(&root)
            .map_err(|_| AppError::StopOutside)?;
        let text = slash_path(rel);
        if text.is_empty() {
            return Err(AppError::StopOutside);
        }
        return Ok(text);
    }
    if absolute {
        return Err(AppError::StopOutside);
    }
    let text = util::rel_slash(raw);
    if text.is_empty()
        || text
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(AppError::StopOutside);
    }
    Ok(text)
}

fn slash_path(path: &std::path::Path) -> String {
    path.components()
        .filter_map(|part| match part {
            std::path::Component::Normal(text) => Some(text.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn protected(rel: &str) -> bool {
    let name = rel.trim_matches('/');
    if name.is_empty() {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    lower == ".git"
        || lower == ".gitonlan"
        || lower == ".gitignore"
        || lower == ".gitattributes"
        || lower.starts_with(".git/")
        || lower.starts_with(".gitonlan/")
}

fn tracked_under(ctx: &Ctx, rel: &str) -> Result<Vec<String>, AppError> {
    let output = ctx.git.run(
        GitCall::new(["ls-files", "-z", "--", rel])
            .literal()
            .log(LogMode::OnError),
    )?;
    if output.code != 0 {
        return Err(classify("", &output));
    }
    Ok(output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| util::rel_slash(&String::from_utf8_lossy(part)))
        .collect())
}

fn path_status(ctx: &Ctx, rel: &str) -> Result<String, AppError> {
    let output = ctx.git.run(
        GitCall::new(["status", "--porcelain", "--", rel])
            .literal()
            .log(LogMode::OnError),
    )?;
    if output.code != 0 {
        return Err(classify("", &output));
    }
    Ok(output.stdout_text())
}

fn ignore_rule(rel: &str, directory: bool) -> String {
    if directory {
        format!("/{rel}/")
    } else {
        format!("/{rel}")
    }
}

fn read_ignore(project: &std::path::Path) -> String {
    std::fs::read(project.join(".gitignore"))
        .map(|bytes| util::decode_source(&bytes))
        .unwrap_or_default()
}

fn write_ignore(project: &std::path::Path, text: &str) -> Result<(), AppError> {
    std::fs::write(project.join(".gitignore"), text)?;
    Ok(())
}

fn ignore_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
}

fn rule_parts(line: &str) -> Option<(&str, bool)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
        return None;
    }
    if line.contains(['*', '?', '[']) {
        return None;
    }
    let directory = line.ends_with('/');
    let body = line.trim_start_matches('/').trim_end_matches('/');
    if body.is_empty() {
        return None;
    }
    Some((body, directory))
}

fn same_rule(line: &str, rule: &str) -> bool {
    match (rule_parts(line), rule_parts(rule)) {
        (Some((left, left_dir)), Some((right, right_dir))) => {
            left_dir == right_dir && left.eq_ignore_ascii_case(right)
        }
        _ => false,
    }
}

fn rule_covers(line: &str, rel: &str) -> bool {
    let Some((body, directory)) = rule_parts(line) else {
        return false;
    };
    if body.eq_ignore_ascii_case(rel) {
        return true;
    }
    if !directory {
        return false;
    }
    let prefix = format!("{}/", body.to_ascii_lowercase());
    rel.to_ascii_lowercase().starts_with(&prefix)
}

fn ignore_covers(text: &str, rel: &str) -> bool {
    ignore_lines(text).any(|line| rule_covers(line, rel))
}

fn exact_rule(text: &str, rule: &str) -> bool {
    ignore_lines(text).any(|line| same_rule(line, rule))
}

fn covering_line(text: &str, rel: &str) -> Option<String> {
    ignore_lines(text).find_map(|line| {
        if rule_covers(line, rel)
            && !same_rule(line, &ignore_rule(rel, false))
            && !same_rule(line, &ignore_rule(rel, true))
        {
            Some(line.trim().to_string())
        } else {
            None
        }
    })
}

fn ensure_ignore_rule(text: &str, rule: &str) -> String {
    if exact_rule(text, rule)
        || ignore_covers(text, rule.trim_start_matches('/').trim_end_matches('/'))
    {
        return text.to_string();
    }
    let nl = if text.contains("\r\n") || !text.contains('\n') {
        "\r\n"
    } else {
        "\n"
    };
    let mut body = text.to_string();
    if !body.is_empty() && !body.ends_with('\n') {
        body.push_str(nl);
    }
    body.push_str(rule);
    body.push_str(nl);
    body
}

fn without_rule(text: &str, rule: &str) -> String {
    let nl = if text.contains("\r\n") || !text.contains('\n') {
        "\r\n"
    } else {
        "\n"
    };
    let kept: Vec<&str> = ignore_lines(text)
        .filter(|line| !same_rule(line, rule))
        .collect();
    if kept.is_empty() {
        return String::new();
    }
    format!("{}{nl}", kept.join(nl))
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
