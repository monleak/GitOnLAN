use std::collections::{HashSet, VecDeque};

use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitCall, LogMode, classify};
use crate::model::{DiffKind, DiffLine, DiffText, FileStatus, WorkFile};
use crate::util::{self, project_join};

pub fn list(ctx: &Ctx) -> Result<Vec<WorkFile>, AppError> {
    let mut files: Vec<WorkFile> = git::status_entries(&ctx.git)?
        .into_iter()
        .filter(|entry| !is_gitonlan(&entry.path))
        .map(|entry| WorkFile {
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
    if is_unmerged(entry.x, entry.y) {
        return Err(AppError::Conflict);
    }
    util::require_writable_files(&project, &[rel.clone()])?;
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

/// Bỏ mọi thay đổi chưa lưu (trừ file đang trùng). Bản đang có chép vào `data\bo-qua`.
pub fn discard_all(ctx: &Ctx) -> Result<(), AppError> {
    git::require_writable(&ctx.git)?;
    let project = ctx
        .project_path()
        .ok_or(AppError::Message("project".into()))?;
    let entries = git::status_entries(&ctx.git)?;
    let mut paths = Vec::new();
    for entry in &entries {
        if is_gitonlan(&entry.path) || is_unmerged(entry.x, entry.y) {
            continue;
        }
        paths.push(util::rel_slash(&entry.path));
    }
    if paths.is_empty() {
        return Ok(());
    }
    util::require_writable_files(&project, &paths)?;
    for path in paths {
        discard(ctx, &path)?;
    }
    Ok(())
}

pub struct WorkText {
    pub binary: bool,
    pub text: String,
}

pub fn read_text(ctx: &Ctx, path: &str) -> Result<WorkText, AppError> {
    let project = project_of(ctx)?;
    let rel = editable_rel(&project, path)?;
    let full = project_join(&project, &rel);
    if full.is_dir() {
        return Err(AppError::StopMissing);
    }
    if !full.is_file() {
        return Ok(WorkText {
            binary: false,
            text: String::new(),
        });
    }
    let bytes = std::fs::read(&full).unwrap_or_default();
    if util::looks_binary(&bytes) {
        return Ok(WorkText {
            binary: true,
            text: String::new(),
        });
    }
    Ok(WorkText {
        binary: false,
        text: util::decode_source(&bytes).replace("\r\n", "\n").replace('\r', "\n"),
    })
}

pub fn write_text(ctx: &Ctx, path: &str, text: &str) -> Result<(), AppError> {
    git::require_writable(&ctx.git)?;
    let project = project_of(ctx)?;
    let rel = editable_rel(&project, path)?;
    util::require_writable_files(&project, &[rel.clone()])?;
    let full = project_join(&project, &rel);
    if full.is_dir() {
        return Err(AppError::StopMissing);
    }
    let original = if full.is_file() {
        std::fs::read(&full).unwrap_or_default()
    } else {
        Vec::new()
    };
    if util::looks_binary(&original) {
        return Err(AppError::Hunk);
    }
    let bytes = encode_edited(text, &original);
    let name = full
        .file_name()
        .map(|item| item.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".into());
    let tmp = full.with_file_name(format!(".{name}.gitonlan.tmp"));
    util::atomic_write(&full, &tmp, &bytes)?;
    Ok(())
}

/// Đưa một hunk của `git diff HEAD` về đúng bản đã lưu. Bản đang có được chép vào `data\bo-qua`.
pub fn discard_hunk(ctx: &Ctx, path: &str, index: u32) -> Result<(), AppError> {
    git::require_writable(&ctx.git)?;
    let project = project_of(ctx)?;
    let rel = util::rel_slash(path);
    let entries = git::status_entries(&ctx.git)?;
    let Some(entry) = entries
        .iter()
        .find(|entry| util::same_rel(&entry.path, &rel))
    else {
        return Ok(());
    };
    if is_unmerged(entry.x, entry.y) {
        return Err(AppError::Conflict);
    }
    util::require_writable_files(&project, &[rel.clone()])?;
    let output = ctx.git.run(
        GitCall::new([
            "diff",
            "-U3",
            "--no-color",
            "--no-ext-diff",
            "HEAD",
            "--",
            &rel,
        ])
        .literal()
        .log(LogMode::Silent)
        .ok_codes(&[0, 1]),
    )?;
    if output.code > 1 {
        return Err(classify("", &output));
    }
    let raw = util::decode_source(&output.stdout);
    if raw.lines().any(|line| line.starts_with("Binary files ")) {
        return Err(AppError::Hunk);
    }
    let hunks = util::diff_hunks(&raw);
    let Some(hunk) = hunks.get(index as usize) else {
        return Err(AppError::Hunk);
    };
    let src = project_join(&project, &rel);
    let original = if src.is_file() {
        std::fs::read(&src).unwrap_or_default()
    } else {
        Vec::new()
    };
    if util::looks_binary(&original) {
        return Err(AppError::Hunk);
    }
    let text = util::decode_source(&original);
    let next = util::reverse_hunk(&text, hunk).map_err(|_| AppError::Hunk)?;
    if src.is_file() {
        let dest = util::aside_path(&ctx.paths, &rel);
        util::copy_file_to(&src, &dest)?;
    }
    if next.is_empty() && (entry.x == b'?' || entry.y == b'?') {
        if src.exists() {
            std::fs::remove_file(&src)?;
        }
        return Ok(());
    }
    let mut bytes = next.into_bytes();
    if original.starts_with(&[0xEF, 0xBB, 0xBF]) && !bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        let mut with = vec![0xEF, 0xBB, 0xBF];
        with.extend(bytes);
        bytes = with;
    }
    let name = src
        .file_name()
        .map(|item| item.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".into());
    let tmp = src.with_file_name(format!(".{name}.gitonlan.tmp"));
    util::atomic_write(&src, &tmp, &bytes)?;
    Ok(())
}

fn is_unmerged(x: u8, y: u8) -> bool {
    x == b'U' || y == b'U' || (x == b'A' && y == b'A') || (x == b'D' && y == b'D')
}

fn editable_rel(project: &std::path::Path, path: &str) -> Result<String, AppError> {
    let rel = util::rel_slash(path);
    if rel.is_empty()
        || rel == ".git"
        || rel.starts_with(".git/")
        || rel == ".gitonlan"
        || rel.starts_with(".gitonlan/")
    {
        return Err(AppError::StopProtected);
    }
    let full = project_join(project, &rel);
    if !full.starts_with(project) {
        return Err(AppError::StopOutside);
    }
    Ok(rel)
}

fn encode_edited(text: &str, original: &[u8]) -> Vec<u8> {
    let crlf = original.windows(2).any(|pair| pair == b"\r\n");
    let mut body = text.replace("\r\n", "\n").replace('\r', "\n");
    if crlf {
        body = body.replace('\n', "\r\n");
    }
    let mut out = Vec::new();
    if original.starts_with(&[0xEF, 0xBB, 0xBF]) {
        out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    }
    out.extend(body.as_bytes());
    out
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
                        hunk: None,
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

pub(crate) fn binary_diff() -> DiffText {
    DiffText {
        binary: true,
        text: String::new(),
        hidden_lines: 0,
        lines: Vec::new(),
        missing: String::new(),
    }
}

/// Nội dung một phía, không đánh dấu thêm hay mất.
pub(crate) fn plain_file(bytes: &[u8]) -> DiffText {
    if util::looks_binary(bytes) {
        return binary_diff();
    }
    let text = util::decode_source(bytes);
    let lines = text
        .lines()
        .enumerate()
        .map(|(index, line)| DiffLine {
            kind: DiffKind::Ctx,
            text: line.to_string(),
            old_no: None,
            new_no: Some((index as u32).saturating_add(1)),
            hunk: None,
        })
        .collect();
    text_diff(lines)
}

fn text_diff(lines: Vec<DiffLine>) -> DiffText {
    let (text, lines, hidden) = util::finish_diff(lines);
    DiffText {
        binary: false,
        text,
        hidden_lines: hidden,
        lines,
        missing: String::new(),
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

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectNode {
    pub name: String,
    pub path: String,
    pub directory: bool,
    pub ignored: bool,
    pub own_rule: bool,
    pub protected: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectLookup {
    pub nodes: Vec<ProjectNode>,
    pub truncated: bool,
}

pub fn list_children(ctx: &Ctx, raw: &str) -> Result<Vec<ProjectNode>, AppError> {
    let project = project_of(ctx)?;
    let rel = if raw.trim().is_empty() {
        String::new()
    } else {
        resolve_rel(&project, raw)?
    };
    let dir = if rel.is_empty() {
        project.clone()
    } else {
        project_join(&project, &rel)
    };
    if !dir.is_dir() {
        return Err(AppError::StopMissing);
    }
    let mut nodes = read_level(&dir, &rel)?;
    annotate(ctx, &mut nodes, &read_ignore(&project))?;
    nodes.sort_by(node_order);
    Ok(nodes)
}

pub fn search_project(ctx: &Ctx, query: &str) -> Result<ProjectLookup, AppError> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Ok(ProjectLookup {
            nodes: Vec::new(),
            truncated: false,
        });
    }
    let project = project_of(ctx)?;
    let ignore = read_ignore(&project);
    let mut matches = Vec::new();
    let mut truncated = false;
    let mut visited = 0usize;
    let mut queue = VecDeque::from([String::new()]);
    while let Some(rel) = queue.pop_front() {
        if truncated {
            break;
        }
        let dir = if rel.is_empty() {
            project.clone()
        } else {
            project_join(&project, &rel)
        };
        let mut children = match read_level(&dir, &rel) {
            Ok(children) => children,
            Err(_) => continue,
        };
        visited += children.len();
        if visited > 8_000 {
            truncated = true;
            children.truncate(children.len().saturating_sub(visited - 8_000));
        }
        annotate(ctx, &mut children, &ignore)?;
        children.sort_by(node_order);
        for child in children {
            if child.path.to_lowercase().contains(&needle) {
                if matches.len() >= 200 {
                    truncated = true;
                } else {
                    matches.push(child.clone());
                }
            }
            if child.directory && !child.ignored && !truncated {
                queue.push_back(child.path);
            }
        }
    }
    Ok(ProjectLookup {
        nodes: matches,
        truncated,
    })
}

pub fn ignored_rules(ctx: &Ctx) -> Result<Vec<ProjectNode>, AppError> {
    let project = project_of(ctx)?;
    let mut nodes = Vec::new();
    for line in ignore_lines(&read_ignore(&project)) {
        let Some((body, directory)) = rule_parts(line) else {
            continue;
        };
        let path = util::rel_slash(body);
        if path.is_empty()
            || protected(&path)
            || path.split('/').any(|part| part == "." || part == "..")
        {
            continue;
        }
        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
        nodes.push(ProjectNode {
            name,
            path,
            directory,
            ignored: true,
            own_rule: true,
            protected: false,
        });
    }
    nodes.sort_by(node_order);
    nodes.dedup_by(|left, right| {
        left.directory == right.directory && left.path.eq_ignore_ascii_case(&right.path)
    });
    Ok(nodes)
}

pub fn stop_paths(ctx: &Ctx, raws: &[String]) -> Result<(), AppError> {
    let kept = chosen_paths(ctx, raws, true)?;
    for rel in &kept {
        let project = project_of(ctx)?;
        let full = project_join(&project, rel);
        let tracked = tracked_under(ctx, rel)?;
        if !full.exists() && tracked.is_empty() {
            return Err(AppError::StopMissing);
        }
    }
    for rel in &kept {
        stop_sending(ctx, rel)?;
    }
    Ok(())
}

pub fn restore_paths(ctx: &Ctx, raws: &[String]) -> Result<(), AppError> {
    let kept = chosen_paths(ctx, raws, false)?;
    for rel in kept {
        send_path_again(ctx, &rel)?;
    }
    Ok(())
}

fn read_level(dir: &std::path::Path, rel: &str) -> Result<Vec<ProjectNode>, AppError> {
    let mut nodes = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if hidden_name(&name) {
            continue;
        }
        let path = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        if hidden_name(path.split('/').next().unwrap_or(&path)) {
            continue;
        }
        let directory = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
        nodes.push(ProjectNode {
            name,
            path,
            directory,
            ignored: false,
            own_rule: false,
            protected: false,
        });
    }
    Ok(nodes)
}

fn annotate(ctx: &Ctx, nodes: &mut [ProjectNode], ignore: &str) -> Result<(), AppError> {
    let paths: Vec<String> = nodes.iter().map(|node| node.path.clone()).collect();
    let hit = ignored_paths(ctx, &paths)?;
    for node in nodes {
        node.protected = protected(&node.path);
        node.own_rule = exact_rule(ignore, &ignore_rule(&node.path, node.directory));
        node.ignored = node.own_rule
            || hit.contains(&node.path.to_lowercase())
            || ignore_covers(ignore, &node.path);
    }
    Ok(())
}

fn ignored_paths(ctx: &Ctx, paths: &[String]) -> Result<HashSet<String>, AppError> {
    let mut hit = HashSet::new();
    for chunk in paths.chunks(50) {
        if chunk.is_empty() {
            continue;
        }
        let mut body = Vec::new();
        for path in chunk {
            body.extend(path.as_bytes());
            body.push(0);
        }
        let output = ctx.git.run(
            GitCall::new(["check-ignore", "-z", "--stdin"])
                .log(LogMode::OnError)
                .ok_codes(&[0, 1])
                .stdin(body),
        )?;
        if output.code > 1 {
            return Err(classify("", &output));
        }
        for part in output.stdout.split(|byte| *byte == 0) {
            if part.is_empty() {
                continue;
            }
            hit.insert(util::rel_slash(&String::from_utf8_lossy(part)).to_lowercase());
        }
    }
    Ok(hit)
}

fn chosen_paths(ctx: &Ctx, raws: &[String], drop_children: bool) -> Result<Vec<String>, AppError> {
    if raws.is_empty() {
        return Err(AppError::StopMissing);
    }
    let project = project_of(ctx)?;
    let mut rels = Vec::new();
    for raw in raws {
        let rel = resolve_rel(&project, raw)?;
        if protected(&rel) {
            return Err(AppError::StopProtected);
        }
        rels.push(rel);
    }
    rels.sort_by(|left, right| {
        if drop_children {
            left.to_lowercase().cmp(&right.to_lowercase())
        } else {
            left.len()
                .cmp(&right.len())
                .then(left.to_lowercase().cmp(&right.to_lowercase()))
        }
    });
    rels.dedup_by(|left, right| left.eq_ignore_ascii_case(right));
    if !drop_children {
        return Ok(rels);
    }
    let mut kept: Vec<String> = Vec::new();
    for rel in rels {
        if kept.iter().any(|parent| path_under(parent, &rel)) {
            continue;
        }
        kept.retain(|child| !path_under(&rel, child));
        kept.push(rel);
    }
    Ok(kept)
}

fn path_under(parent: &str, child: &str) -> bool {
    let parent = parent.trim_matches('/');
    child.len() > parent.len()
        && child.as_bytes().get(parent.len()) == Some(&b'/')
        && child[..parent.len()].eq_ignore_ascii_case(parent)
}

fn node_order(left: &ProjectNode, right: &ProjectNode) -> std::cmp::Ordering {
    right
        .directory
        .cmp(&left.directory)
        .then_with(|| left.path.to_lowercase().cmp(&right.path.to_lowercase()))
}

fn hidden_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == ".git" || lower == ".gitonlan"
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
