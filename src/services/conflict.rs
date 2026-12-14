use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitCall, LogMode, author_config, classify};
use crate::model::{ConflictKind, Side};
use crate::services::working_files;
use crate::util::{self, form_group_key};

#[derive(Clone, Debug)]
pub struct ConflictFile {
    pub path: String,
    #[allow(dead_code)]
    pub binary: bool,
    pub group: Option<String>,
    pub stage2: bool,
    pub stage3: bool,
}

pub fn list_files(ctx: &Ctx) -> Result<Vec<ConflictFile>, AppError> {
    let paths = git::unmerged_paths(&ctx.git);
    let mut files = Vec::new();
    for path in paths {
        let rel = util::rel_slash(&path);
        let binary = is_binary(ctx, &rel)?;
        let group = form_group_key(&rel);
        let stage2 = stage_exists(ctx, &rel, b'2')?;
        let stage3 = stage_exists(ctx, &rel, b'3')?;
        files.push(ConflictFile {
            path: rel,
            binary,
            group,
            stage2,
            stage3,
        });
    }
    files.sort_by(|a, b| {
        a.group
            .cmp(&b.group)
            .then(a.path.to_lowercase().cmp(&b.path.to_lowercase()))
    });
    Ok(files)
}

pub fn apply_choices(
    ctx: &Ctx,
    choices: &[(String, Side)],
    kind: ConflictKind,
) -> Result<(), AppError> {
    git::require_writable(&ctx.git)?;
    let files = list_files(ctx)?;
    let mut expanded: Vec<(String, Side)> = Vec::new();
    for (path, side) in choices {
        let rel = util::rel_slash(path);
        let group = form_group_key(&rel);
        if let Some(group) = group {
            for file in files
                .iter()
                .filter(|file| file.group.as_deref() == Some(group.as_str()))
            {
                if !expanded.iter().any(|(have, _)| have == &file.path) {
                    expanded.push((file.path.clone(), *side));
                }
            }
        }
        if !expanded.iter().any(|(have, _)| have == &rel) {
            expanded.push((rel, *side));
        }
    }
    for (path, side) in expanded {
        apply_one(ctx, &path, side, kind)?;
    }
    Ok(())
}

/// Cột trái là bản của mình, cột phải là bản kia. Sau stash pop hai stage đổi chỗ.
pub fn file_diff(
    ctx: &Ctx,
    path: &str,
    kind: ConflictKind,
) -> Result<crate::model::DiffText, AppError> {
    let rel = util::rel_slash(path);
    let files = list_files(ctx)?;
    let Some(file) = files
        .into_iter()
        .find(|file| util::same_rel(&file.path, &rel))
    else {
        return Err(AppError::Message("conflict".into()));
    };
    let (mine, theirs) = match kind {
        ConflictKind::StashPop => (b'3', b'2'),
        _ => (b'2', b'3'),
    };
    let mine_has = stage_exists(ctx, &file.path, mine)?;
    let theirs_has = stage_exists(ctx, &file.path, theirs)?;
    let missing = match (mine_has, theirs_has) {
        (true, false) => "right",
        (false, true) => "left",
        _ => "",
    };
    if file.binary {
        let mut diff = working_files::binary_diff();
        diff.missing = missing.to_string();
        return Ok(diff);
    }
    let mut diff = match (mine_has, theirs_has) {
        (false, false) => working_files::plain_file(b""),
        (true, false) => {
            working_files::plain_file(&read_stage(ctx, &file.path, mine)?.unwrap_or_default())
        }
        (false, true) => {
            working_files::plain_file(&read_stage(ctx, &file.path, theirs)?.unwrap_or_default())
        }
        (true, true) => {
            let left = format!(":{}:{}", mine as char, file.path);
            let right = format!(":{}:{}", theirs as char, file.path);
            working_files::load_diff(ctx, vec!["diff".into(), "-U3".into(), left, right])?
        }
    };
    diff.missing = missing.to_string();
    Ok(diff)
}

pub fn finish(ctx: &Ctx, kind: ConflictKind, author: &str) -> Result<(), AppError> {
    git::require_writable(&ctx.git)?;
    if !git::unmerged_paths(&ctx.git).is_empty() {
        return Err(AppError::Conflict);
    }
    match kind {
        ConflictKind::Merge => {
            if ctx.git.marker_exists("MERGE_HEAD") {
                let output = ctx.git.run(author_config(
                    GitCall::new(["commit", "--no-edit"]).log(LogMode::Always),
                    author,
                ))?;
                if output.code != 0 {
                    return Err(classify("", &output));
                }
            }
        }
        ConflictKind::Revert => git::finish_revert(&ctx.git)?,
        ConflictKind::StashPop => {
            let reset = ctx
                .git
                .run(GitCall::new(["reset", "-q"]).log(LogMode::Always))?;
            if reset.code != 0 {
                return Err(classify("", &reset));
            }
            if let Some(index) = git::pull_stash_index(&ctx.git)? {
                let spec = format!("stash@{{{index}}}");
                let drop = ctx.git.run(
                    GitCall::new(["stash", "drop", &spec])
                        .log(LogMode::Always)
                        .ok_codes(&[0, 1]),
                )?;
                if drop.code > 1 {
                    return Err(classify("", &drop));
                }
            }
            git::clear_pull_stash(&ctx.git)?;
        }
    }
    Ok(())
}

fn apply_one(ctx: &Ctx, path: &str, side: Side, kind: ConflictKind) -> Result<(), AppError> {
    if side == Side::Manual {
        let added = ctx.git.run(
            GitCall::new(["add", "--", path])
                .literal()
                .log(LogMode::Always),
        )?;
        if added.code == 0 {
            return Ok(());
        }
        let removed = ctx.git.run(
            GitCall::new(["rm", "-f", "--", path])
                .literal()
                .log(LogMode::Always),
        )?;
        return if removed.code == 0 {
            Ok(())
        } else {
            Err(classify("", &removed))
        };
    }
    let flag = match (kind, side) {
        (ConflictKind::StashPop, Side::Mine) => "--theirs",
        (ConflictKind::StashPop, Side::Theirs) => "--ours",
        (_, Side::Mine) => "--ours",
        (_, Side::Theirs) => "--theirs",
        (_, Side::Manual) => unreachable!(),
    };
    let stage = match (kind, side) {
        (ConflictKind::StashPop, Side::Mine) => b'3',
        (ConflictKind::StashPop, Side::Theirs) => b'2',
        (_, Side::Theirs) => b'3',
        _ => b'2',
    };
    if !stage_exists(ctx, path, stage)? {
        let removed = ctx.git.run(
            GitCall::new(["rm", "-f", "--", path])
                .literal()
                .log(LogMode::Always),
        )?;
        return if removed.code == 0 {
            Ok(())
        } else {
            Err(classify("", &removed))
        };
    }
    let checkout = ctx.git.run(
        GitCall::new(["checkout", flag, "--", path])
            .literal()
            .log(LogMode::Always),
    )?;
    if checkout.code != 0 {
        return Err(classify("", &checkout));
    }
    let added = ctx.git.run(
        GitCall::new(["add", "--", path])
            .literal()
            .log(LogMode::Always),
    )?;
    if added.code != 0 {
        return Err(classify("", &added));
    }
    Ok(())
}

fn read_stage(ctx: &Ctx, path: &str, stage: u8) -> Result<Option<Vec<u8>>, AppError> {
    if !stage_exists(ctx, path, stage)? {
        return Ok(None);
    }
    let spec = format!(":{}:{path}", stage as char);
    let output = ctx.git.run(
        GitCall::new(["cat-file", "blob", &spec])
            .log(LogMode::Silent)
            .ok_codes(&[0, 128]),
    )?;
    if output.code != 0 {
        return Err(classify("", &output));
    }
    Ok(Some(output.stdout))
}

fn stage_exists(ctx: &Ctx, path: &str, stage: u8) -> Result<bool, AppError> {
    let output = ctx.git.run(
        GitCall::new(["ls-files", "-u", "-z", "--", path])
            .literal()
            .log(LogMode::Silent)
            .ok_codes(&[0, 1]),
    )?;
    if output.code > 1 {
        return Err(classify("", &output));
    }
    let text = output.stdout_text();
    Ok(text.split('\0').any(|row| {
        row.split_whitespace().nth(2) == Some(std::str::from_utf8(&[stage]).unwrap_or(""))
    }))
}

fn is_binary(ctx: &Ctx, path: &str) -> Result<bool, AppError> {
    let output = ctx.git.run(
        GitCall::new(["diff", "--numstat", "-z", "--", path])
            .literal()
            .log(LogMode::Silent)
            .ok_codes(&[0, 1]),
    )?;
    let text = output.stdout_text();
    Ok(text.split('\0').any(|row| row.starts_with("-\t-")))
}
