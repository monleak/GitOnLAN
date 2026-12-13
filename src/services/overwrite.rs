use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, LogCommit};
use crate::model::{LockAction, LockInfo};
use crate::services::push;
use crate::util::share_ref;

#[derive(Clone)]
pub struct OverwritePlan {
    pub share: String,
    pub oid: String,
    pub commits: Vec<LogCommit>,
}

pub fn plan(ctx: &Ctx, share: &str) -> Result<OverwritePlan, AppError> {
    push::fetch_share(ctx, share)?;
    let reference = share_ref(share);
    let oid = git::rev_parse(&ctx.git, &reference)?;
    if git::merge_base(&ctx.git, git::LOCAL, &reference)?.is_none() {
        return Err(AppError::Message("unrelated".into()));
    }
    let local = git::rev_parse(&ctx.git, git::LOCAL)?;
    let ahead = local != oid && !git::is_ancestor(&ctx.git, &oid, git::LOCAL)?;
    let behind = local != oid && !git::is_ancestor(&ctx.git, git::LOCAL, &oid)?;
    if !(ahead && behind) {
        return Err(AppError::Message(relation_name(ahead, behind).into()));
    }
    let commits = git::read_log(
        &ctx.git,
        &format!("{}..{reference}", git::LOCAL),
        None,
        true,
    )?;
    Ok(OverwritePlan {
        share: share.to_string(),
        oid,
        commits,
    })
}

pub fn run(
    ctx: &Ctx,
    plan: &OverwritePlan,
    choice: &dyn Fn(&str, &LockInfo) -> LockAction,
) -> Result<(), AppError> {
    push::fetch_share(ctx, &plan.share)?;
    let oid = git::rev_parse(&ctx.git, &share_ref(&plan.share))?;
    if oid != plan.oid {
        return Err(AppError::StalePreview);
    }
    match push::push_exact(ctx, &plan.share, git::LOCAL, Some(&plan.oid), choice) {
        crate::model::ShareOutcome::Pushed => Ok(()),
        crate::model::ShareOutcome::Newer => Err(AppError::StalePreview),
        crate::model::ShareOutcome::Locked(info) => Err(AppError::Locked(info)),
        crate::model::ShareOutcome::Unreachable => {
            Err(AppError::ShareUnreachable(plan.share.clone()))
        }
        crate::model::ShareOutcome::Empty => Err(AppError::EmptyShare),
        crate::model::ShareOutcome::Missing => {
            Err(AppError::ShareUnreachable(plan.share.clone()))
        }
        crate::model::ShareOutcome::Occupied => Err(AppError::ShareOccupied(plan.share.clone())),
        crate::model::ShareOutcome::Unrelated => Err(AppError::Message("unrelated".into())),
        crate::model::ShareOutcome::Cancelled => Err(AppError::Cancelled),
        crate::model::ShareOutcome::Failed(detail) => Err(AppError::Message(detail)),
    }
}

fn relation_name(ahead: bool, behind: bool) -> &'static str {
    match (ahead, behind) {
        (false, false) => "match",
        (true, false) => "newer",
        (false, true) => "local",
        (true, true) => "diverged",
    }
}
