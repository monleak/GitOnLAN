use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git;
use crate::model::{LockAction, LockInfo};
use crate::services::push::{self, PushReport};
use crate::services::share_watch::{self, ShareSnapshot, Watch};
use crate::util::share_ref;

pub fn inspect(ctx: &Ctx) -> Result<Watch, AppError> {
    let mut watch = share_watch::watch(ctx)?;
    apply_older(ctx, &mut watch.rows)?;
    Ok(watch)
}

/// Đọc lại quan hệ và commit trên từng ổ từ ref vừa fetch hoặc vừa đẩy, không ra mạng.
pub fn recall(ctx: &Ctx) -> Result<Watch, AppError> {
    let mut watch = share_watch::recall(ctx)?;
    apply_older(ctx, &mut watch.rows)?;
    Ok(watch)
}

pub fn update_older(
    ctx: &Ctx,
    choice: &dyn Fn(&str, &LockInfo) -> LockAction,
) -> Result<PushReport, AppError> {
    let mut rows = share_watch::watch(ctx)?.rows;
    apply_older(ctx, &mut rows)?;
    let Some(newest) = newest_oid(ctx, &rows)? else {
        return Ok(PushReport { items: Vec::new() });
    };
    let mut items = Vec::new();
    for row in rows.iter().filter(|row| row.older_than.is_some()) {
        items.push((
            row.url.clone(),
            push::push_exact(ctx, &row.url, &newest, None, choice),
        ));
    }
    Ok(PushReport { items })
}

fn apply_older(ctx: &Ctx, rows: &mut [ShareSnapshot]) -> Result<(), AppError> {
    let reached: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.relation.is_some_and(|relation| relation.counts()))
        .map(|(index, _)| index)
        .collect();
    let mut newest_hosts = Vec::new();
    for index in &reached {
        let reference = share_ref(&rows[*index].url);
        let contains_all = reached.iter().all(|other| {
            if rows[*other].oid == rows[*index].oid {
                return true;
            }
            let other_ref = share_ref(&rows[*other].url);
            git::is_ancestor(&ctx.git, &other_ref, &reference).unwrap_or(false)
        });
        if contains_all {
            newest_hosts.push(rows[*index].host.clone());
        }
    }
    if newest_hosts.is_empty() || newest_hosts.len() == reached.len() {
        return Ok(());
    }
    let name = newest_hosts[0].clone();
    for index in &reached {
        if !newest_hosts
            .iter()
            .any(|host| host == &rows[*index].host && rows[*index].oid == rows[reached[0]].oid)
        {
            let is_newest = reached.iter().all(|other| {
                rows[*other].oid == rows[*index].oid
                    || git::is_ancestor(
                        &ctx.git,
                        &share_ref(&rows[*other].url),
                        &share_ref(&rows[*index].url),
                    )
                    .unwrap_or(false)
            });
            if !is_newest {
                rows[*index].older_than = Some(name.clone());
            }
        }
    }
    Ok(())
}

fn newest_oid(ctx: &Ctx, rows: &[ShareSnapshot]) -> Result<Option<String>, AppError> {
    let reached: Vec<&ShareSnapshot> = rows
        .iter()
        .filter(|row| row.relation.is_some_and(|relation| relation.counts()))
        .collect();
    for row in &reached {
        let reference = share_ref(&row.url);
        let contains_all = reached.iter().all(|other| {
            other.oid == row.oid
                || git::is_ancestor(&ctx.git, &share_ref(&other.url), &reference).unwrap_or(false)
        });
        if contains_all && reached.iter().any(|other| other.older_than.is_some()) {
            return Ok(Some(row.oid.clone()));
        }
    }
    Ok(None)
}
