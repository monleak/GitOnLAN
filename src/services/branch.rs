use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitCall, LogMode, author_config, classify};
use crate::l10n::Strings;
use crate::model::{ConflictKind, Side};
use crate::services::conflict::{self, ConflictFile};

#[derive(Clone, Debug)]
pub struct BranchInfo {
    pub name: String,
    pub current: bool,
}

pub fn list(ctx: &Ctx) -> Result<Vec<BranchInfo>, AppError> {
    let output = ctx.git.run(
        GitCall::new(["branch", "--format=%(refname:short)"])
            .worktree(false)
            .log(LogMode::OnError),
    )?;
    if output.code != 0 {
        return Err(classify("", &output));
    }
    let current = git::repo_info(&ctx.git).branch;
    let mut names: Vec<BranchInfo> = output
        .stdout_text()
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| BranchInfo {
            current: name == current,
            name: name.to_string(),
        })
        .collect();
    names.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(names)
}

pub fn create_and_switch(ctx: &Ctx, name: &str) -> Result<(), AppError> {
    git::require_writable(&ctx.git)?;
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::Message("empty".into()));
    }
    let output = ctx
        .git
        .run(GitCall::new(["switch", "-c", name]).log(LogMode::Always))?;
    map_switch(output)
}

pub fn switch_to(ctx: &Ctx, name: &str) -> Result<(), AppError> {
    git::require_writable(&ctx.git)?;
    let output = ctx
        .git
        .run(GitCall::new(["switch", name]).log(LogMode::Always))?;
    map_switch(output)
}

pub fn merge_into_current(
    ctx: &Ctx,
    name: &str,
    resolve: &dyn Fn(ConflictKind, &[ConflictFile]) -> Option<Vec<(String, Side)>>,
) -> Result<(), AppError> {
    git::require_writable(&ctx.git)?;
    let author = ctx.author();
    if author.trim().is_empty() {
        return Err(AppError::NoAuthor);
    }
    let message = Strings::load(ctx.language()).fmt("msg.merge_branch", &[name]);
    let output = ctx.git.run(author_config(
        GitCall::new(["merge", "-m", &message, name])
            .log(LogMode::Always)
            .ok_codes(&[0, 1]),
        &author,
    ))?;
    if output.code != 0 && !ctx.git.marker_exists("MERGE_HEAD") {
        return Err(classify("", &output));
    }
    loop {
        let files = conflict::list_files(ctx)?;
        if files.is_empty() {
            break;
        }
        let Some(choices) = resolve(ConflictKind::Merge, &files) else {
            return Err(AppError::Conflict);
        };
        conflict::apply_choices(ctx, &choices, ConflictKind::Merge)?;
    }
    if ctx.git.marker_exists("MERGE_HEAD") {
        conflict::finish(ctx, ConflictKind::Merge, &author)?;
    }
    Ok(())
}

fn map_switch(output: crate::git::GitOutput) -> Result<(), AppError> {
    if output.code == 0 {
        Ok(())
    } else {
        Err(classify("", &output))
    }
}
