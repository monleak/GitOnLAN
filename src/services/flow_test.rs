use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use crate::ctx::Ctx;
use crate::error::AppError;
use crate::git::{self, GitRunner};
use crate::log::Logger;
use crate::model::{
    AttachGroup, CommitKind, ConflictKind, DiffKind, FileStatus, LockAction, Presence, Relation,
    ShareOutcome, Side,
};
use crate::paths::AppPaths;
use crate::services::attach;
use crate::services::commit;
use crate::services::conflict;
use crate::services::first_commit;
use crate::services::history;
use crate::services::project::{self, FolderKind, ProjectConfig};
use crate::services::push;
use crate::services::settings::{self, Settings};
use crate::services::share_watch;
use crate::services::working_files;

fn git_exe() -> Option<PathBuf> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("dist")
        .join("mingit")
        .join("cmd")
        .join("git.exe");
    path.is_file().then_some(path)
}

fn temp_app(name: &str, git: &Path) -> (PathBuf, Arc<Ctx>) {
    let root = std::env::temp_dir().join(format!(
        "gitonlan-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    ));
    let _ = fs::remove_dir_all(&root);
    let paths = AppPaths::from_root(root.clone()).with_git_exe(git.to_path_buf());
    paths.ensure_dirs().unwrap();
    crate::util::write_gitconfig(&paths).unwrap();
    let mut settings = Settings::default();
    settings.language = "vi".into();
    settings.last_author = "Nguyễn Văn A".into();
    settings.authors = vec!["Nguyễn Văn A".into()];
    settings::save(&paths, &settings).unwrap();
    let ctx = Arc::new(Ctx {
        git: GitRunner::new(&paths, Logger::new(paths.log_file.clone())),
        log: Logger::new(paths.log_file.clone()),
        machine: "PC-01".into(),
        busy: AtomicBool::new(false),
        cancel: std::sync::Arc::new(AtomicBool::new(false)),
        settings: Mutex::new(settings),
        project: Mutex::new(ProjectConfig::default()),
        paths,
    });
    (root, ctx)
}

fn watched(ctx: &Ctx) -> share_watch::ShareSnapshot {
    let watch = share_watch::watch(ctx).unwrap();
    watch.rows.into_iter().next().unwrap()
}

fn init_bare(ctx: &Ctx, share: &Path) {
    let parent = share.parent().unwrap();
    fs::create_dir_all(parent).unwrap();
    let output = raw(ctx, parent, &["init", "--bare", &share.to_string_lossy()]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let pointed = raw(
        ctx,
        parent,
        &[
            "--git-dir",
            &share.to_string_lossy(),
            "symbolic-ref",
            "HEAD",
            "refs/heads/main",
        ],
    );
    assert!(
        pointed.status.success(),
        "{}",
        String::from_utf8_lossy(&pointed.stderr)
    );
}

fn raw(ctx: &Ctx, dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(&ctx.paths.git_exe)
        .current_dir(dir)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", &ctx.paths.gitconfig)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .unwrap()
}

fn commit_file(ctx: &Ctx, path: &Path, body: &str) {
    let project = ctx.project_path().unwrap();
    fs::write(project.join(path), body).unwrap();
    let added = ctx.git.run(git::GitCall::new(["add", "-A"])).unwrap();
    assert_eq!(added.code, 0, "{}", added.stderr_text());
    let committed = ctx
        .git
        .run(git::author_config(
            git::GitCall::new(["commit", "-m", "note"]),
            "Nguyễn Văn A",
        ))
        .unwrap();
    assert_eq!(committed.code, 0, "{}", committed.stderr_text());
}

#[test]
fn first_copy_then_attach_hides_gitonlan() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("flow", &git);
    let project = root.join("project");
    let share = root.join("share.git");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(project.join("bin")).unwrap();
    fs::write(project.join("src").join("App.cs"), "class App {}\r\n").unwrap();
    fs::write(project.join("bin").join("App.exe"), "binary").unwrap();
    fs::create_dir_all(&share).unwrap();
    project::bind(&ctx, &project).unwrap();
    assert!(project::add_share(&ctx, &share.to_string_lossy()));

    let report =
        first_commit::create_first(&ctx, &["bin/".into(), "obj/".into()], &|_| {}, &|_, _| {
            LockAction::Skip
        })
        .unwrap();
    assert!(project.join(".git").is_dir());
    assert!(
        report
            .outcomes
            .iter()
            .any(|(_, outcome)| matches!(outcome, ShareOutcome::Pushed))
    );
    assert!(working_files::list(&ctx).unwrap().is_empty());
    let listed = ctx
        .git
        .run(git::GitCall::new(["ls-files"]))
        .unwrap()
        .stdout_text();
    assert!(!listed.contains(".gitonlan"), "{listed}");
    let status = ctx
        .git
        .run(git::GitCall::new(["status", "--porcelain"]))
        .unwrap()
        .stdout_text();
    assert!(!status.contains(".gitonlan"), "{status}");

    let (root2, ctx2) = temp_app("attach", &git);
    let project2 = root2.join("project");
    fs::create_dir_all(project2.join("src")).unwrap();
    fs::create_dir_all(project2.join("bin")).unwrap();
    fs::write(
        project2.join("src").join("App.cs"),
        "class App { int x; }\r\n",
    )
    .unwrap();
    fs::write(project2.join("src").join("Local.cs"), "class Local {}\r\n").unwrap();
    fs::write(project2.join("bin").join("noise.exe"), "nope").unwrap();
    fs::write(project2.join(".gitignore"), "old\r\n").unwrap();
    project::bind(&ctx2, &project2).unwrap();
    assert!(project::add_share(&ctx2, &share.to_string_lossy()));

    let mut session = attach::prepare(&ctx2, &share.to_string_lossy()).unwrap();
    let paths: Vec<_> = session.files.iter().map(|file| file.path.clone()).collect();
    assert!(
        paths.iter().any(|path| path.ends_with("Local.cs")),
        "{paths:?}"
    );
    assert!(!paths.iter().any(|path| path.contains("bin/")), "{paths:?}");
    assert!(paths.iter().any(|path| path.ends_with("App.cs")));
    assert!(!paths.iter().any(|path| path == ".gitignore"));
    for file in &mut session.files {
        if file.group == AttachGroup::OnlyLocal {
            file.take_share = false;
        }
    }
    attach::apply(&ctx2, &session).unwrap();
    let dirty = working_files::list(&ctx2).unwrap();
    assert!(dirty.iter().any(|file| file.path.ends_with("Local.cs")));
    assert!(dirty.iter().any(|file| file.path.ends_with("App.cs")));

    let _ = crate::util::remove_dir_force(&root);
    let _ = crate::util::remove_dir_force(&root2);
}

#[test]
fn config_round_trip_and_five_open_results() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("open", &git);
    let plain = root.join("plain");
    fs::create_dir_all(&plain).unwrap();
    assert_eq!(
        project::classify(&ctx.git, &plain).unwrap(),
        FolderKind::NoGit
    );
    project::bind(&ctx, &plain).unwrap();
    project::add_share(&ctx, r"\\MAY\dev\app.git");
    let loaded = project::load(&plain);
    assert_eq!(loaded.shares, vec![r"\\MAY\dev\app.git"]);
    let hidden = unsafe {
        let wide = crate::util::wide_path(&plain.join(".gitonlan"));
        windows::Win32::Storage::FileSystem::GetFileAttributesW(windows::core::PCWSTR(
            wide.as_ptr(),
        ))
    };
    assert_ne!(
        hidden,
        windows::Win32::Storage::FileSystem::INVALID_FILE_ATTRIBUTES
    );
    assert_ne!(
        hidden & windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_HIDDEN.0,
        0
    );

    let parent = root.join("parent");
    fs::create_dir_all(parent.join("child")).unwrap();
    assert!(raw(&ctx, &parent, &["init", "-b", "main"]).status.success());
    match project::classify(&ctx.git, &parent.join("child")).unwrap() {
        FolderKind::InsideRepo { root: found } => assert!(project::same_dir(&found, &parent)),
        other => panic!("{other:?}"),
    }

    let linked = root.join("linked");
    fs::create_dir_all(&linked).unwrap();
    fs::write(linked.join(".git"), "gitdir: C:/nowhere\n").unwrap();
    assert_eq!(
        project::classify(&ctx.git, &linked).unwrap(),
        FolderKind::GitFile
    );

    let fresh = root.join("fresh");
    fs::create_dir_all(&fresh).unwrap();
    assert!(raw(&ctx, &fresh, &["init", "-b", "main"]).status.success());
    assert_eq!(
        project::classify(&ctx.git, &fresh).unwrap(),
        FolderKind::NoCommit
    );
    fs::write(fresh.join("a.txt"), "a\n").unwrap();
    assert!(raw(&ctx, &fresh, &["add", "a.txt"]).status.success());
    assert!(
        raw(
            &ctx,
            &fresh,
            &[
                "-c",
                "user.name=A",
                "-c",
                "user.email=a@b.c",
                "commit",
                "-m",
                "a"
            ]
        )
        .status
        .success()
    );
    assert_eq!(
        project::classify(&ctx.git, &fresh).unwrap(),
        FolderKind::HasCommit
    );
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn master_pushes_to_share_main_without_rename() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("master", &git);
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    assert!(
        raw(&ctx, &project, &["init", "-b", "master"])
            .status
            .success()
    );
    fs::write(project.join("a.txt"), "a\n").unwrap();
    assert!(raw(&ctx, &project, &["add", "a.txt"]).status.success());
    assert!(
        raw(
            &ctx,
            &project,
            &[
                "-c",
                "user.name=A",
                "-c",
                "user.email=a@b.c",
                "commit",
                "-m",
                "a"
            ]
        )
        .status
        .success()
    );
    project::bind(&ctx, &project).unwrap();
    let info = git::repo_info(&ctx.git);
    assert!(info.missing_main);
    assert_eq!(info.branch, "master");
    let share = root.join("share.git");
    let donor = root.join("donor");
    fs::create_dir_all(&donor).unwrap();
    init_bare(&ctx, &share);
    assert!(raw(&ctx, &donor, &["init", "-b", "main"]).status.success());
    fs::write(donor.join("remote.txt"), "remote\n").unwrap();
    assert!(raw(&ctx, &donor, &["add", "remote.txt"]).status.success());
    assert!(
        raw(
            &ctx,
            &donor,
            &[
                "-c",
                "user.name=B",
                "-c",
                "user.email=b@b.c",
                "commit",
                "-m",
                "remote"
            ]
        )
        .status
        .success()
    );
    assert!(
        raw(
            &ctx,
            &donor,
            &["push", &share.to_string_lossy(), "main:refs/heads/main"]
        )
        .status
        .success()
    );
    project::add_share(&ctx, &share.to_string_lossy());
    let row = watched(&ctx);
    assert_eq!(row.relation, Some(Relation::Unrelated));
    assert!(!row.oid.is_empty());
    let report = push::push_all(&ctx, &|_, _| LockAction::Skip).unwrap();
    assert!(matches!(report.items[0].1, ShareOutcome::Unrelated));
    assert_eq!(git::repo_info(&ctx.git).branch, "master");
    let empty = root.join("empty.git");
    fs::create_dir_all(&empty).unwrap();
    let seeded =
        first_commit::seed_empty(&ctx, &empty.to_string_lossy(), &|_, _| LockAction::Skip).unwrap();
    assert!(matches!(seeded, ShareOutcome::Pushed));
    let local = git::rev_parse(&ctx.git, "HEAD").unwrap();
    let remote = raw(&ctx, &empty, &["rev-parse", "refs/heads/main"]);
    assert!(
        remote.status.success(),
        "{}",
        String::from_utf8_lossy(&remote.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&remote.stdout).trim(), local);
    assert_eq!(git::repo_info(&ctx.git).branch, "master");
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn empty_share_is_not_created_by_push() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("empty", &git);
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    project::bind(&ctx, &project).unwrap();
    project::ensure_repo(&ctx).unwrap();
    commit_file(&ctx, Path::new("a.txt"), "a\n");
    let share = root.join("missing.git");
    project::add_share(&ctx, &share.to_string_lossy());
    let row = watched(&ctx);
    assert_eq!(row.presence, Presence::Missing);
    assert!(row.relation.is_none());
    assert!(!row.reachable);
    assert!(matches!(
        push::push_one(&ctx, &share.to_string_lossy(), "main", None, &|_, _| {
            LockAction::Skip
        }),
        ShareOutcome::Missing
    ));
    assert!(!share.exists());
    project::remove_share(&ctx, &share.to_string_lossy());
    let blank = root.join("blank");
    fs::create_dir_all(&blank).unwrap();
    project::add_share(&ctx, &blank.to_string_lossy());
    let row = watched(&ctx);
    assert_eq!(row.presence, Presence::Reachable);
    assert_eq!(row.relation, Some(Relation::Empty));
    assert!(matches!(
        push::push_one(&ctx, &blank.to_string_lossy(), "main", None, &|_, _| {
            LockAction::Skip
        }),
        ShareOutcome::Empty
    ));
    assert!(!blank.join("HEAD").exists());
    project::remove_share(&ctx, &blank.to_string_lossy());
    let bare = root.join("bare.git");
    init_bare(&ctx, &bare);
    project::add_share(&ctx, &bare.to_string_lossy());
    let row = watched(&ctx);
    assert_eq!(row.presence, Presence::Reachable);
    assert_eq!(row.relation, Some(Relation::Empty));
    project::remove_share(&ctx, &bare.to_string_lossy());
    let published = first_commit::publish(&ctx, &share.to_string_lossy(), &|_, _| LockAction::Skip);
    assert!(matches!(published, ShareOutcome::Missing));
    assert!(!share.exists());
    let err = first_commit::seed_empty(&ctx, &share.to_string_lossy(), &|_, _| LockAction::Skip)
        .unwrap_err();
    assert!(matches!(err, AppError::ShareMissing(_)));
    assert!(!share.exists());
    fs::create_dir_all(&share).unwrap();
    let outcome =
        first_commit::seed_empty(&ctx, &share.to_string_lossy(), &|_, _| LockAction::Skip).unwrap();
    assert!(matches!(outcome, ShareOutcome::Pushed));
    assert!(share.join("HEAD").is_file());
    let occupied = root.join("occupied");
    fs::create_dir_all(&occupied).unwrap();
    fs::write(occupied.join("note.txt"), "nope").unwrap();
    project::add_share(&ctx, &occupied.to_string_lossy());
    let row = watched(&ctx);
    assert_eq!(row.presence, Presence::Reachable);
    assert_eq!(row.relation, Some(Relation::Occupied));
    assert!(matches!(
        push::push_one(&ctx, &occupied.to_string_lossy(), "main", None, &|_, _| {
            LockAction::Skip
        }),
        ShareOutcome::Occupied
    ));
    let err = first_commit::seed_empty(&ctx, &occupied.to_string_lossy(), &|_, _| LockAction::Skip)
        .unwrap_err();
    assert!(matches!(err, AppError::ShareOccupied(_)));
    assert!(occupied.join("note.txt").is_file());
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn push_points_each_share_at_the_new_commit() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("push-tip", &git);
    let project = root.join("project");
    let share = root.join("share.git");
    fs::create_dir_all(&project).unwrap();
    project::bind(&ctx, &project).unwrap();
    project::ensure_repo(&ctx).unwrap();
    commit_file(&ctx, Path::new("a.txt"), "a\n");
    let first = git::rev_parse(&ctx.git, "HEAD").unwrap();
    let share_path = share.to_string_lossy().to_string();
    fs::create_dir_all(&share).unwrap();
    project::add_share(&ctx, &share_path);
    let seeded = first_commit::seed_empty(&ctx, &share_path, &|_, _| LockAction::Skip).unwrap();
    assert!(matches!(seeded, ShareOutcome::Pushed));
    assert_eq!(
        git::rev_parse(&ctx.git, &crate::util::share_ref(&share_path)).unwrap(),
        first
    );

    commit_file(&ctx, Path::new("b.txt"), "b\n");
    let second = git::rev_parse(&ctx.git, "HEAD").unwrap();
    assert_ne!(first, second);
    let report = push::push_all(&ctx, &|_, _| LockAction::Skip).unwrap();
    assert!(matches!(report.items[0].1, ShareOutcome::Pushed));
    assert_eq!(
        git::rev_parse(&ctx.git, &crate::util::share_ref(&share_path)).unwrap(),
        second
    );
    let remote = raw(&ctx, &share, &["rev-parse", "refs/heads/main"]);
    assert!(
        remote.status.success(),
        "{}",
        String::from_utf8_lossy(&remote.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&remote.stdout).trim(), second);

    let row = share_watch::recall(&ctx)
        .unwrap()
        .rows
        .into_iter()
        .next()
        .unwrap();
    assert_eq!(row.oid, second);
    assert_eq!(row.relation, Some(Relation::Match));
    assert_eq!(row.summary, "note");
    let tips = history::share_tips(&ctx);
    assert!(tips.iter().all(|(_, oid)| oid == &second));
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn unrelated_attach_keeps_backup_until_cancel() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("unrelated", &git);
    let project = root.join("project");
    let other = root.join("other");
    let share = root.join("share.git");
    fs::create_dir_all(&project).unwrap();
    fs::create_dir_all(&other).unwrap();
    init_bare(&ctx, &share);
    assert!(raw(&ctx, &other, &["init", "-b", "main"]).status.success());
    fs::write(other.join("remote.txt"), "remote\n").unwrap();
    assert!(raw(&ctx, &other, &["add", "remote.txt"]).status.success());
    assert!(
        raw(
            &ctx,
            &other,
            &[
                "-c",
                "user.name=A",
                "-c",
                "user.email=a@b.c",
                "commit",
                "-m",
                "remote"
            ]
        )
        .status
        .success()
    );
    assert!(
        raw(
            &ctx,
            &other,
            &["push", &share.to_string_lossy(), "main:refs/heads/main"]
        )
        .status
        .success()
    );
    project::bind(&ctx, &project).unwrap();
    project::ensure_repo(&ctx).unwrap();
    commit_file(&ctx, Path::new("local.txt"), "local\n");
    let before = git::rev_parse(&ctx.git, "main").unwrap();
    let session = attach::prepare(&ctx, &share.to_string_lossy()).unwrap();
    let backup = session.backup.clone().unwrap();
    assert!(backup.starts_with("truoc-ghep-"));
    attach::cancel(&ctx, &session);
    assert_eq!(git::rev_parse(&ctx.git, "main").unwrap(), before);
    let names = ctx
        .git
        .run(git::GitCall::new(["branch", "--list", &backup]))
        .unwrap()
        .stdout_text();
    assert!(names.trim().is_empty(), "{names}");
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn user_stash_and_remote_survive_pull() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("stash", &git);
    let project = root.join("project");
    let share = root.join("share.git");
    let side = root.join("side");
    fs::create_dir_all(&project).unwrap();
    fs::create_dir_all(&side).unwrap();
    init_bare(&ctx, &share);
    project::bind(&ctx, &project).unwrap();
    project::ensure_repo(&ctx).unwrap();
    fs::write(project.join(".gitattributes"), "* text=auto eol=crlf\r\n").unwrap();
    commit_file(&ctx, Path::new("a.txt"), "base\n");
    commit_file(&ctx, Path::new("b.txt"), "b\n");
    assert!(
        raw(
            &ctx,
            &project,
            &["push", &share.to_string_lossy(), "main:refs/heads/main"]
        )
        .status
        .success()
    );
    assert!(
        raw(&ctx, &side, &["clone", &share.to_string_lossy(), "."])
            .status
            .success()
    );
    fs::write(side.join("a.txt"), "share\n").unwrap();
    assert!(raw(&ctx, &side, &["add", "a.txt"]).status.success());
    assert!(
        raw(
            &ctx,
            &side,
            &[
                "-c",
                "user.name=B",
                "-c",
                "user.email=b@b.c",
                "commit",
                "-m",
                "share"
            ]
        )
        .status
        .success()
    );
    let pushed = raw(&ctx, &side, &["push", "origin", "main"]);
    assert!(
        pushed.status.success(),
        "{}",
        String::from_utf8_lossy(&pushed.stderr)
    );
    fs::write(project.join("b.txt"), "dirty-b\n").unwrap();
    let stashed = ctx
        .git
        .run(git::GitCall::new([
            "stash", "push", "-m", "user", "--", "b.txt",
        ]))
        .unwrap();
    assert_eq!(stashed.code, 0, "{}", stashed.stderr_text());
    let user_oid = ctx
        .git
        .run(git::GitCall::new(["rev-parse", "refs/stash"]).worktree(false))
        .unwrap()
        .stdout_trimmed();
    fs::write(
        project.join(".git").join("config"),
        "[remote \"origin\"]\n\turl = keep\n",
    )
    .unwrap();
    let before_config = fs::read_to_string(project.join(".git").join("config")).unwrap();
    fs::write(project.join("a.txt"), "dirty-a\n").unwrap();
    project::add_share(&ctx, &share.to_string_lossy());
    let preview = crate::services::pull::preview_share(&ctx, &share.to_string_lossy()).unwrap();
    let outcome = crate::services::pull::apply(
        &ctx,
        &preview,
        &|_, files| {
            Some(
                files
                    .iter()
                    .map(|file| (file.path.clone(), Side::Theirs))
                    .collect(),
            )
        },
        &|_, _| LockAction::Skip,
    )
    .unwrap();
    assert!(!outcome.paused);
    let list = ctx
        .git
        .run(git::GitCall::new(["stash", "list", "--format=%H %s"]).worktree(false))
        .unwrap()
        .stdout_text();
    assert!(list.contains(&user_oid), "{list}");
    assert!(list.contains("user"), "{list}");
    assert_eq!(
        fs::read_to_string(project.join(".git").join("config")).unwrap(),
        before_config
    );
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn cancel_and_failed_first_commit_keep_existing_git() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("keep", &git);
    let project = root.join("project");
    let share = root.join("share.git");
    fs::create_dir_all(&project).unwrap();
    init_bare(&ctx, &share);
    let donor = root.join("donor");
    fs::create_dir_all(&donor).unwrap();
    assert!(raw(&ctx, &donor, &["init", "-b", "main"]).status.success());
    fs::write(donor.join("a.txt"), "a\n").unwrap();
    assert!(raw(&ctx, &donor, &["add", "a.txt"]).status.success());
    assert!(
        raw(
            &ctx,
            &donor,
            &[
                "-c",
                "user.name=A",
                "-c",
                "user.email=a@b.c",
                "commit",
                "-m",
                "a"
            ]
        )
        .status
        .success()
    );
    assert!(
        raw(
            &ctx,
            &donor,
            &["push", &share.to_string_lossy(), "main:refs/heads/main"]
        )
        .status
        .success()
    );

    assert!(
        raw(&ctx, &project, &["init", "-b", "main"])
            .status
            .success()
    );
    project::bind(&ctx, &project).unwrap();
    project::add_share(&ctx, &share.to_string_lossy());
    let err =
        match first_commit::create_first(&ctx, &["bin/".into()], &|_| {}, &|_, _| LockAction::Skip)
        {
            Err(err) => err,
            Ok(_) => panic!("expected history"),
        };
    assert!(matches!(err, AppError::ShareHasHistory(_)));
    assert!(project.join(".git").join("HEAD").is_file());

    fs::write(project.join("local.txt"), "local\n").unwrap();
    let session = attach::prepare(&ctx, &share.to_string_lossy()).unwrap();
    attach::cancel(&ctx, &session);
    assert!(project.join(".git").is_dir());
    let head = ctx
        .git
        .run(
            git::GitCall::new(["rev-parse", "--verify", "HEAD"])
                .worktree(false)
                .ok_codes(&[0, 1]),
        )
        .unwrap();
    assert_ne!(head.code, 0);
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn switching_projects_keeps_each_share_list() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("switch", &git);
    let left = root.join("left");
    let right = root.join("right");
    fs::create_dir_all(&left).unwrap();
    fs::create_dir_all(&right).unwrap();
    project::bind(&ctx, &left).unwrap();
    project::add_share(&ctx, r"\\LEFT\dev\a.git");
    project::bind(&ctx, &right).unwrap();
    project::add_share(&ctx, r"\\RIGHT\dev\b.git");
    assert_eq!(project::load(&right).shares, vec![r"\\RIGHT\dev\b.git"]);
    project::bind(&ctx, &left).unwrap();
    assert_eq!(ctx.read_config().shares, vec![r"\\LEFT\dev\a.git"]);
    assert_eq!(
        ctx.project_path().as_deref(),
        Some(left.as_path())
    );
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn root_commit_history_lists_real_files() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("hist", &git);
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("fềđuaw.gf"), "abc\n").unwrap();
    fs::write(project.join("test1.dd"), "one\n").unwrap();
    project::bind(&ctx, &project).unwrap();
    first_commit::create_first(&ctx, &[], &|_| {}, &|_, _| LockAction::Skip).unwrap();

    let rows = history::list(&ctx, &[]).unwrap();
    assert_eq!(rows.len(), 1);
    let files = history::files(&ctx, &rows[0].oid).unwrap();
    let paths: Vec<_> = files.iter().map(|file| file.path.as_str()).collect();
    assert!(paths.contains(&"fềđuaw.gf"), "{paths:?}");
    assert!(paths.contains(&"test1.dd"), "{paths:?}");
    assert!(paths.contains(&".gitignore"), "{paths:?}");
    assert!(
        files.iter().all(|file| file.status == FileStatus::Added),
        "{files:?}"
    );
    let diff = history::diff(&ctx, &rows[0].oid, "test1.dd", FileStatus::Added).unwrap();
    assert!(
        diff.lines.iter().any(|line| line.text.contains("one")),
        "{diff:?}"
    );
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn share_history_lists_commits_only_on_the_drive() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("share-hist", &git);
    let project = root.join("project");
    let share = root.join("share.git");
    let side = root.join("side");
    fs::create_dir_all(&project).unwrap();
    fs::create_dir_all(&side).unwrap();
    project::bind(&ctx, &project).unwrap();
    project::ensure_repo(&ctx).unwrap();
    commit_file(&ctx, Path::new("a.txt"), "a\n");
    let share_path = share.to_string_lossy().to_string();
    fs::create_dir_all(&share).unwrap();
    project::add_share(&ctx, &share_path);
    let seeded = first_commit::seed_empty(&ctx, &share_path, &|_, _| LockAction::Skip).unwrap();
    assert!(matches!(seeded, ShareOutcome::Pushed));

    assert!(
        raw(&ctx, &side, &["clone", &share_path, "."])
            .status
            .success(),
        "clone"
    );
    fs::write(side.join("b.txt"), "b\n").unwrap();
    assert!(raw(&ctx, &side, &["add", "b.txt"]).status.success());
    assert!(
        raw(
            &ctx,
            &side,
            &[
                "-c",
                "user.name=B",
                "-c",
                "user.email=b@b.c",
                "commit",
                "-m",
                "on the drive"
            ]
        )
        .status
        .success()
    );
    assert!(
        raw(&ctx, &side, &["push", "origin", "main"])
            .status
            .success()
    );

    push::fetch_share(&ctx, &share_path).unwrap();
    let rows = history::list_range(
        &ctx,
        &crate::util::share_ref(&share_path),
        &history::share_tips(&ctx),
    )
    .unwrap();
    assert_eq!(rows[0].subject, "on the drive");
    assert!(rows.len() >= 2);
    let local = history::list(&ctx, &[]).unwrap();
    assert!(local.iter().all(|row| row.subject != "on the drive"));
    let files = history::files(&ctx, &rows[0].oid).unwrap();
    assert!(files.iter().any(|file| file.path == "b.txt"), "{files:?}");
    let diff = history::diff(&ctx, &rows[0].oid, "b.txt", FileStatus::Added).unwrap();
    assert!(
        diff.lines.iter().any(|line| line.text.contains('b')),
        "{diff:?}"
    );
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn index_lock_reports_busy() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("lock", &git);
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    project::bind(&ctx, &project).unwrap();
    project::ensure_repo(&ctx).unwrap();
    fs::write(project.join("a.txt"), "a\n").unwrap();
    fs::write(project.join(".git").join("index.lock"), "busy").unwrap();
    let err = match ctx.git.run(git::GitCall::new(["add", "a.txt"])) {
        Err(err) => err,
        Ok(output) => panic!("expected busy, got {}", output.stderr_text()),
    };
    assert!(matches!(err, AppError::GitBusy));
    let _ = fs::remove_file(project.join(".git").join("index.lock"));
    let _ = crate::util::remove_dir_force(&root);
}

fn project_with_share(name: &str, git: &Path) -> (PathBuf, Arc<Ctx>, PathBuf) {
    let (root, ctx) = temp_app(name, git);
    let project = root.join("project");
    let share = root.join("share.git");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(&share).unwrap();
    fs::write(project.join("src").join("App.cs"), "class App {}\r\n").unwrap();
    project::bind(&ctx, &project).unwrap();
    assert!(project::add_share(&ctx, &share.to_string_lossy()));
    first_commit::create_first(&ctx, &[], &|_| {}, &|_, _| LockAction::Skip).unwrap();
    (root, ctx, project)
}

#[test]
fn send_commits_when_shares_are_not_ahead() {
    let Some(git) = git_exe() else { return };
    let (root, ctx, project) = project_with_share("send-ok", &git);
    let before = git::rev_parse(&ctx.git, "HEAD").unwrap();
    fs::write(
        project.join("src").join("App.cs"),
        "class App { void Luu() {} }\r\n",
    )
    .unwrap();
    let noted = std::cell::Cell::new(0);
    let report = commit::send(
        &ctx,
        CommitKind::Fix,
        "Sửa nút lưu",
        "",
        "",
        "",
        &|| noted.set(noted.get() + 1),
    )
    .unwrap();
    assert!(report.committed);
    assert_eq!(noted.get(), 1);
    assert!(report.push.is_none());
    assert_ne!(git::rev_parse(&ctx.git, "HEAD").unwrap(), before);
    let share = root.join("share.git");
    let remote = raw(
        &ctx,
        &root,
        &["--git-dir", &share.to_string_lossy(), "rev-parse", "HEAD"],
    );
    assert!(
        remote.status.success(),
        "{}",
        String::from_utf8_lossy(&remote.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&remote.stdout).trim(), before);
    let status = ctx
        .git
        .run(git::GitCall::new(["status", "--porcelain"]))
        .unwrap()
        .stdout_text();
    assert!(!status.contains("App.cs"), "{status}");
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn send_holds_when_a_share_has_newer_commits() {
    let Some(git) = git_exe() else { return };
    let (root, ctx, project) = project_with_share("send-ahead", &git);
    let share = root.join("share.git");
    let other = root.join("other");
    let cloned = raw(
        &ctx,
        &root,
        &["clone", &share.to_string_lossy(), &other.to_string_lossy()],
    );
    assert!(
        cloned.status.success(),
        "{}",
        String::from_utf8_lossy(&cloned.stderr)
    );
    fs::write(other.join("src").join("App.cs"), "class App { int y; }\r\n").unwrap();
    assert!(raw(&ctx, &other, &["add", "-A"]).status.success());
    let committed = raw(
        &ctx,
        &other,
        &[
            "-c",
            "user.name=Tran Thi B",
            "-c",
            "user.email=b@b.c",
            "commit",
            "-m",
            "sua tren may khac",
        ],
    );
    assert!(
        committed.status.success(),
        "{}",
        String::from_utf8_lossy(&committed.stderr)
    );
    let pushed = raw(&ctx, &other, &["push", "origin", "HEAD:main"]);
    assert!(
        pushed.status.success(),
        "{}",
        String::from_utf8_lossy(&pushed.stderr)
    );

    let before = git::rev_parse(&ctx.git, "HEAD").unwrap();
    fs::write(
        project.join("src").join("App.cs"),
        "class App { void Luu() {} }\r\n",
    )
    .unwrap();
    let noted = std::cell::Cell::new(0);
    let report = commit::send(
        &ctx,
        CommitKind::Fix,
        "Sửa nút lưu",
        "",
        "",
        "",
        &|| noted.set(noted.get() + 1),
    )
    .unwrap();
    assert!(!report.committed);
    assert_eq!(noted.get(), 0);
    let items = report.push.unwrap().items;
    assert!(
        items
            .iter()
            .any(|(_, outcome)| matches!(outcome, ShareOutcome::Newer)),
        "{items:?}"
    );
    assert_eq!(git::rev_parse(&ctx.git, "HEAD").unwrap(), before);
    let status = ctx
        .git
        .run(git::GitCall::new(["status", "--porcelain"]))
        .unwrap()
        .stdout_text();
    assert!(status.contains("App.cs"), "{status}");
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn stop_sending_drops_a_tracked_folder_and_can_restore_a_file() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("untrack", &git);
    let project = root.join("project");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(project.join("bin").join("Debug")).unwrap();
    fs::write(project.join("src").join("App.cs"), "class App {}\r\n").unwrap();
    fs::write(project.join("src").join("Note.cs"), "class Note {}\r\n").unwrap();
    fs::write(
        project.join("bin").join("Debug").join("out.txt"),
        "built\r\n",
    )
    .unwrap();
    project::bind(&ctx, &project).unwrap();
    project::ensure_repo(&ctx).unwrap();
    commit_file(&ctx, Path::new("src/App.cs"), "class App {}\r\n");

    working_files::stop_sending(&ctx, "bin").unwrap();
    let ignore = fs::read_to_string(project.join(".gitignore")).unwrap();
    assert!(ignore.contains("/bin/"), "{ignore}");
    assert!(project.join("bin").join("Debug").join("out.txt").is_file());
    commit::commit_index(&ctx, "Nguyễn Văn A", "Bỏ bin").unwrap();
    let tree = ctx
        .git
        .run(git::GitCall::new(["ls-tree", "-r", "--name-only", "HEAD"]))
        .unwrap()
        .stdout_text();
    assert!(!tree.contains("out.txt"), "{tree}");
    assert!(tree.contains("src/App.cs"), "{tree}");
    assert!(project.join("bin").join("Debug").join("out.txt").is_file());
    fs::write(
        project.join("bin").join("Debug").join("out.txt"),
        "again\r\n",
    )
    .unwrap();
    fs::write(
        project.join("src").join("App.cs"),
        "class App { int x; }\r\n",
    )
    .unwrap();
    let status = ctx
        .git
        .run(git::GitCall::new(["status", "--porcelain"]))
        .unwrap()
        .stdout_text();
    assert!(status.contains("App.cs"), "{status}");
    assert!(!status.contains("out.txt"), "{status}");

    working_files::stop_sending(&ctx, "src/Note.cs").unwrap();
    let note = ctx
        .git
        .run(git::GitCall::new([
            "status",
            "--porcelain",
            "--",
            "src/Note.cs",
        ]))
        .unwrap()
        .stdout_text();
    assert!(note.contains("Note.cs"), "{note}");
    working_files::send_path_again(&ctx, "src/Note.cs").unwrap();
    let restored = ctx
        .git
        .run(git::GitCall::new([
            "status",
            "--porcelain",
            "--",
            "src/Note.cs",
        ]))
        .unwrap()
        .stdout_text();
    assert!(!restored.contains("Note.cs"), "{restored}");
    let ignore = fs::read_to_string(project.join(".gitignore")).unwrap();
    assert!(!ignore.contains("Note.cs"), "{ignore}");

    let err = working_files::stop_sending(&ctx, ".gitignore").unwrap_err();
    assert!(matches!(err, AppError::StopProtected));
    let err = working_files::send_path_again(&ctx, "bin/Debug/out.txt").unwrap_err();
    assert!(matches!(err, AppError::StopCovered(_)), "{err:?}");
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn project_picker_stays_inside_the_project_and_stops_many() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("picker", &git);
    let project = root.join("project");
    fs::create_dir_all(project.join("src").join("Form")).unwrap();
    fs::create_dir_all(project.join("bin").join("Debug")).unwrap();
    fs::create_dir_all(project.join(".gitonlan")).unwrap();
    fs::write(
        project.join("src").join("Form").join("DonHang.cs"),
        "class DonHang {}\r\n",
    )
    .unwrap();
    fs::write(
        project.join("bin").join("Debug").join("out.txt"),
        "built\r\n",
    )
    .unwrap();
    fs::write(project.join(".gitonlan").join("config.json"), "{}\r\n").unwrap();
    fs::write(project.join(".gitignore"), "# keep\r\n").unwrap();
    fs::write(root.join("outside-note.txt"), "nope\r\n").unwrap();
    project::bind(&ctx, &project).unwrap();
    project::ensure_repo(&ctx).unwrap();

    let listed = working_files::list_children(&ctx, "").unwrap();
    let names: Vec<_> = listed
        .iter()
        .map(|node| node.name.to_lowercase())
        .collect::<Vec<_>>();
    assert!(names.contains(&"src".to_string()), "{names:?}");
    assert!(names.contains(&"bin".to_string()), "{names:?}");
    assert!(
        !names
            .iter()
            .any(|name| name == ".git" || name == ".gitonlan"),
        "{names:?}"
    );
    let gitignore = listed
        .iter()
        .find(|node| node.name == ".gitignore")
        .unwrap();
    assert!(gitignore.protected);
    let first_file = listed.iter().position(|node| !node.directory);
    let last_dir = listed.iter().rposition(|node| node.directory);
    assert!(last_dir.unwrap() < first_file.unwrap(), "{names:?}");

    let src = working_files::list_children(&ctx, "src").unwrap();
    assert!(
        src.iter()
            .any(|node| node.path == "src/Form" && node.directory)
    );
    let found = working_files::search_project(&ctx, "donhang").unwrap();
    assert_eq!(
        found.nodes.len(),
        1,
        "{:?}",
        found
            .nodes
            .iter()
            .map(|node| &node.path)
            .collect::<Vec<_>>()
    );
    assert_eq!(found.nodes[0].path, "src/Form/DonHang.cs");
    assert!(
        working_files::search_project(&ctx, "outside-note")
            .unwrap()
            .nodes
            .is_empty()
    );
    assert!(
        working_files::search_project(&ctx, "gitonlan")
            .unwrap()
            .nodes
            .is_empty()
    );
    let err = working_files::list_children(&ctx, "..").unwrap_err();
    assert!(matches!(err, AppError::StopOutside), "{err:?}");

    working_files::stop_paths(
        &ctx,
        &[
            "bin".into(),
            "bin/Debug".into(),
            "src/Form/DonHang.cs".into(),
        ],
    )
    .unwrap();
    let ignore = fs::read_to_string(project.join(".gitignore")).unwrap();
    assert!(ignore.contains("/bin/"), "{ignore}");
    assert!(ignore.contains("/src/Form/DonHang.cs"), "{ignore}");
    assert!(!ignore.to_lowercase().contains("debug"), "{ignore}");
    assert!(project.join("bin").join("Debug").join("out.txt").is_file());
    let rules = working_files::ignored_rules(&ctx).unwrap();
    assert!(
        rules
            .iter()
            .any(|node| node.path == "bin" && node.directory)
    );
    assert!(
        rules
            .iter()
            .any(|node| node.path == "src/Form/DonHang.cs" && !node.directory)
    );
    let bin = working_files::list_children(&ctx, "")
        .unwrap()
        .into_iter()
        .find(|node| node.name == "bin")
        .unwrap();
    assert!(bin.ignored && bin.own_rule);

    working_files::restore_paths(&ctx, &["bin".into(), "src/Form/DonHang.cs".into()]).unwrap();
    let ignore = fs::read_to_string(project.join(".gitignore")).unwrap();
    assert!(!ignore.contains("/bin/"), "{ignore}");
    assert!(!ignore.contains("DonHang"), "{ignore}");
    assert!(
        project
            .join("src")
            .join("Form")
            .join("DonHang.cs")
            .is_file()
    );
    let _ = crate::util::remove_dir_force(&root);
}

/// Bốn commit trên một file. c2 và c4 sửa cùng dòng đầu, c3 sửa dòng cuối:
/// hoàn c3 thì sạch, hoàn c2 thì trùng. Trả về mã của c2 và c3.
fn revert_project(name: &str, git: &Path) -> (PathBuf, Arc<Ctx>, PathBuf, String, String) {
    let (root, ctx) = temp_app(name, git);
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    project::bind(&ctx, &project).unwrap();
    project::ensure_repo(&ctx).unwrap();
    commit_file(&ctx, Path::new("f.txt"), "a\nb\nc\n");
    commit_file(&ctx, Path::new("f.txt"), "A\nb\nc\n");
    let c2 = git::rev_parse(&ctx.git, "HEAD").unwrap();
    commit_file(&ctx, Path::new("f.txt"), "A\nb\nC\n");
    let c3 = git::rev_parse(&ctx.git, "HEAD").unwrap();
    commit_file(&ctx, Path::new("f.txt"), "AA\nb\nC\n");
    (root, ctx, project, c2, c3)
}

fn ref_at(ctx: &Ctx, name: &str) -> Option<String> {
    let output = ctx
        .git
        .run(
            git::GitCall::new(["rev-parse", "--verify", "--quiet", name])
                .worktree(false)
                .ok_codes(&[0, 1]),
        )
        .unwrap();
    (output.code == 0).then(|| output.stdout_trimmed())
}

fn reset_hard(ctx: &Ctx) {
    let output = ctx
        .git
        .run(git::GitCall::new(["reset", "-q", "--hard"]))
        .unwrap();
    assert_eq!(output.code, 0, "{}", output.stderr_text());
}

#[test]
fn foreign_revert_keeps_its_queue() {
    let Some(git) = git_exe() else { return };
    let (root, ctx, project, c2, c3) = revert_project("revert-foreign", &git);
    let dot = project.join(".git");
    let who = ["-c", "user.name=B", "-c", "user.email=b@b.c"];

    let mut start = who.to_vec();
    start.extend(["revert", "--no-edit", c2.as_str(), c3.as_str()]);
    assert!(!raw(&ctx, &project, &start).status.success());
    assert!(dot.join("REVERT_HEAD").is_file());
    let todo = fs::read_to_string(dot.join("sequencer").join("todo")).unwrap();
    assert_eq!(
        todo.lines()
            .filter(|line| line.starts_with("revert "))
            .count(),
        2,
        "{todo}"
    );

    let info = git::repo_info(&ctx.git);
    assert!(info.foreign);
    assert!(info.conflict.is_none());
    assert!(matches!(
        history::start_revert(&ctx, &c3, &|_, _| None),
        Err(AppError::ForeignWork)
    ));
    assert!(matches!(
        conflict::apply_choices(
            &ctx,
            &[("f.txt".to_string(), Side::Mine)],
            ConflictKind::Revert
        ),
        Err(AppError::ForeignWork)
    ));
    assert!(matches!(
        conflict::finish(&ctx, ConflictKind::Revert, "Nguyễn Văn A"),
        Err(AppError::ForeignWork)
    ));
    project::bind(&ctx, &project).unwrap();
    assert!(dot.join("REVERT_HEAD").is_file());
    assert_eq!(
        fs::read_to_string(dot.join("sequencer").join("todo")).unwrap(),
        todo
    );
    assert_eq!(git::unmerged_paths(&ctx.git), vec!["f.txt"]);

    // Công cụ đã bắt đầu vẫn làm tiếp được cả hai commit.
    fs::write(project.join("f.txt"), "a\nb\nC\n").unwrap();
    assert!(raw(&ctx, &project, &["add", "f.txt"]).status.success());
    let mut resume = who.to_vec();
    resume.extend(["revert", "--continue"]);
    let done = raw(&ctx, &project, &resume);
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    assert!(!dot.join("REVERT_HEAD").exists());
    assert!(!dot.join("sequencer").exists());
    assert_eq!(
        fs::read_to_string(project.join("f.txt")).unwrap(),
        "a\nb\nc\n"
    );
    let count = ctx
        .git
        .run(git::GitCall::new(["rev-list", "--count", "HEAD"]).worktree(false))
        .unwrap()
        .stdout_trimmed();
    assert_eq!(count, "6");
    assert!(!git::repo_info(&ctx.git).foreign);
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn first_commit_keeps_existing_ignore_lines() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("ignore-keep", &git);
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join(".gitignore"), "*.user\r\n# mine\r\n").unwrap();
    fs::write(project.join(".gitattributes"), "*.png binary\r\n").unwrap();
    project::bind(&ctx, &project).unwrap();
    first_commit::create_first(
        &ctx,
        &["bin/".into(), "*.user".into(), "obj/".into()],
        &|_| {},
        &|_, _| LockAction::Skip,
    )
    .unwrap();
    let ignore = fs::read_to_string(project.join(".gitignore")).unwrap();
    assert!(ignore.contains("*.user"), "{ignore}");
    assert!(ignore.contains("# mine"), "{ignore}");
    assert!(ignore.contains("bin/"), "{ignore}");
    assert!(ignore.contains("obj/"), "{ignore}");
    assert_eq!(
        ignore.matches("*.user").count(),
        1,
        "không lặp dòng đã có: {ignore}"
    );
    let attr = fs::read_to_string(project.join(".gitattributes")).unwrap();
    assert!(attr.contains("*.png binary"), "{attr}");
    assert!(attr.contains("* text=auto eol=crlf"), "{attr}");
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn attach_mark_reopens_after_prepare() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("attach-mark", &git);
    let project = root.join("project");
    let share = root.join("share.git");
    fs::create_dir_all(&project).unwrap();
    init_bare(&ctx, &share);
    let donor = root.join("donor");
    fs::create_dir_all(&donor).unwrap();
    assert!(raw(&ctx, &donor, &["init", "-b", "main"]).status.success());
    fs::write(donor.join(".gitignore"), "bin/\r\n").unwrap();
    fs::write(donor.join("a.txt"), "a\n").unwrap();
    assert!(raw(&ctx, &donor, &["add", "-A"]).status.success());
    assert!(
        raw(
            &ctx,
            &donor,
            &[
                "-c",
                "user.name=A",
                "-c",
                "user.email=a@b.c",
                "commit",
                "-m",
                "a"
            ]
        )
        .status
        .success()
    );
    assert!(
        raw(
            &ctx,
            &donor,
            &["push", &share.to_string_lossy(), "main:refs/heads/main"]
        )
        .status
        .success()
    );

    fs::write(project.join("local.txt"), "local\n").unwrap();
    fs::write(project.join(".gitignore"), "# local\r\n").unwrap();
    project::bind(&ctx, &project).unwrap();
    let session = attach::prepare(&ctx, &share.to_string_lossy()).unwrap();
    assert!(project.join(".gitonlan").join("attach.json").is_file());
    assert!(!session.resumed);

    // Mô phỏng tắt app: bỏ session trong bộ nhớ, mở lại từ dấu.
    let again = attach::resume(&ctx).unwrap().expect("resume");
    assert!(again.resumed);
    assert_eq!(again.share, session.share);
    assert!(again.files.iter().any(|file| file.path == "local.txt"));
    attach::cancel(&ctx, &again);
    assert!(!project.join(".gitonlan").join("attach.json").exists());
    assert_eq!(
        fs::read_to_string(project.join(".gitignore")).unwrap(),
        "# local\r\n"
    );
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn attach_diff_shows_each_side() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("attach-diff", &git);
    let project = root.join("project");
    let share = root.join("share.git");
    fs::create_dir_all(&project).unwrap();
    init_bare(&ctx, &share);
    let donor = root.join("donor");
    fs::create_dir_all(&donor).unwrap();
    assert!(raw(&ctx, &donor, &["init", "-b", "main"]).status.success());
    fs::write(donor.join(".gitignore"), "bin/\r\n").unwrap();
    fs::write(donor.join("note.txt"), "from-share\n").unwrap();
    fs::write(donor.join("share-only.txt"), "only-on-share\n").unwrap();
    assert!(raw(&ctx, &donor, &["add", "-A"]).status.success());
    assert!(
        raw(
            &ctx,
            &donor,
            &[
                "-c",
                "user.name=A",
                "-c",
                "user.email=a@b.c",
                "commit",
                "-m",
                "a"
            ]
        )
        .status
        .success()
    );
    assert!(
        raw(
            &ctx,
            &donor,
            &["push", &share.to_string_lossy(), "main:refs/heads/main"]
        )
        .status
        .success()
    );
    fs::write(project.join("note.txt"), "from-machine\n").unwrap();
    fs::write(project.join("machine-only.txt"), "only-on-machine\n").unwrap();
    project::bind(&ctx, &project).unwrap();
    let session = attach::prepare(&ctx, &share.to_string_lossy()).unwrap();
    let note = session
        .files
        .iter()
        .find(|file| file.path == "note.txt")
        .unwrap();
    assert_eq!(note.group, AttachGroup::Both);
    assert!(!note.binary);
    let both = attach::file_diff(&ctx, &session, "note.txt").unwrap();
    assert!(both.missing.is_empty(), "{}", both.missing);
    assert!(
        both.lines
            .iter()
            .any(|line| line.kind == DiffKind::Del && line.text == "from-share"),
        "{:?}",
        both.lines
    );
    assert!(
        both.lines
            .iter()
            .any(|line| line.kind == DiffKind::Add && line.text == "from-machine"),
        "{:?}",
        both.lines
    );
    let local = attach::file_diff(&ctx, &session, "machine-only.txt").unwrap();
    assert_eq!(local.missing, "left");
    assert!(
        local
            .lines
            .iter()
            .any(|line| line.kind == DiffKind::Ctx && line.text == "only-on-machine"),
        "{:?}",
        local.lines
    );
    let remote = attach::file_diff(&ctx, &session, "share-only.txt").unwrap();
    assert_eq!(remote.missing, "right");
    assert!(
        remote
            .lines
            .iter()
            .any(|line| line.kind == DiffKind::Ctx && line.text == "only-on-share"),
        "{:?}",
        remote.lines
    );
    assert!(attach::file_diff(&ctx, &session, "missing.txt").is_err());
    attach::cancel(&ctx, &session);
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn conflict_diff_shows_both_sides() {
    let Some(git) = git_exe() else { return };
    let (root, ctx, _project, c2, _c3) = revert_project("conflict-diff", &git);
    let err = history::start_revert(&ctx, &c2, &|_, _| None).unwrap_err();
    assert!(matches!(err, AppError::Conflict), "{err:?}");
    let diff = conflict::file_diff(&ctx, "f.txt", ConflictKind::Revert).unwrap();
    assert!(!diff.binary);
    assert!(
        diff.lines
            .iter()
            .any(|line| line.kind == DiffKind::Del && line.text == "AA"),
        "{:?}",
        diff.lines
    );
    assert!(
        diff.lines
            .iter()
            .any(|line| line.kind == DiffKind::Add && line.text == "a"),
        "{:?}",
        diff.lines
    );
    assert!(conflict::file_diff(&ctx, "missing.txt", ConflictKind::Revert).is_err());
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn own_revert_is_marked_and_cleaned() {
    let Some(git) = git_exe() else { return };
    let (root, ctx, project, c2, c3) = revert_project("revert-own", &git);
    let dot = project.join(".git");
    let file = project.join("f.txt");

    // Hoàn sạch: phần hoàn nằm lại là thay đổi chưa lưu, không còn dấu nào.
    history::start_revert(&ctx, &c3, &|_, _| None).unwrap();
    assert!(!dot.join("REVERT_HEAD").exists());
    assert!(ref_at(&ctx, git::REVERT_REF).is_none());
    assert_eq!(fs::read_to_string(&file).unwrap(), "AA\nb\nc\n");
    reset_hard(&ctx);

    // Hoàn bị trùng, hộp thoại đóng giữa chừng.
    let err = history::start_revert(&ctx, &c2, &|_, _| None).unwrap_err();
    assert!(matches!(err, AppError::Conflict), "{err:?}");
    assert!(dot.join("REVERT_HEAD").is_file());
    assert_eq!(ref_at(&ctx, git::REVERT_REF).as_deref(), Some(c2.as_str()));
    let info = git::repo_info(&ctx.git);
    assert!(!info.foreign);
    assert_eq!(info.conflict, Some(ConflictKind::Revert));
    assert_eq!(info.conflict_count, 1);

    // Lần hoàn mới không đè dấu của lần đang dở.
    assert!(matches!(
        history::start_revert(&ctx, &c3, &|_, _| None),
        Err(AppError::Conflict)
    ));
    assert_eq!(ref_at(&ctx, git::REVERT_REF).as_deref(), Some(c2.as_str()));

    // Mở lại thư mục vẫn nhận ra lần hoàn của app, rồi xử lý xong.
    project::bind(&ctx, &project).unwrap();
    assert_eq!(
        git::repo_info(&ctx.git).conflict,
        Some(ConflictKind::Revert)
    );
    conflict::apply_choices(
        &ctx,
        &[("f.txt".to_string(), Side::Mine)],
        ConflictKind::Revert,
    )
    .unwrap();
    conflict::finish(&ctx, ConflictKind::Revert, "Nguyễn Văn A").unwrap();
    assert!(!dot.join("REVERT_HEAD").exists());
    assert!(ref_at(&ctx, git::REVERT_REF).is_none());
    assert!(git::repo_info(&ctx.git).conflict.is_none());
    reset_hard(&ctx);

    // Dấu còn mà REVERT_HEAD đã mất: mở thư mục thì bỏ dấu.
    git::mark_revert(&ctx.git, &c3).unwrap();
    project::bind(&ctx, &project).unwrap();
    assert!(ref_at(&ctx, git::REVERT_REF).is_none());

    // App tắt ngay sau lệnh hoàn: mở lại thì kết thúc, phần hoàn vẫn còn.
    git::mark_revert(&ctx.git, &c3).unwrap();
    let ran = ctx
        .git
        .run(git::GitCall::new(["revert", "--no-commit", c3.as_str()]))
        .unwrap();
    assert_eq!(ran.code, 0, "{}", ran.stderr_text());
    assert!(dot.join("REVERT_HEAD").is_file());
    project::bind(&ctx, &project).unwrap();
    assert!(!dot.join("REVERT_HEAD").exists());
    assert!(ref_at(&ctx, git::REVERT_REF).is_none());
    assert_eq!(fs::read_to_string(&file).unwrap(), "AA\nb\nc\n");
    reset_hard(&ctx);

    // Công cụ khác hoàn một commit mà chưa lưu: không có dấu, app chỉ đọc.
    assert!(
        raw(&ctx, &project, &["revert", "--no-commit", c3.as_str()])
            .status
            .success()
    );
    assert!(git::repo_info(&ctx.git).foreign);
    project::bind(&ctx, &project).unwrap();
    assert!(dot.join("REVERT_HEAD").is_file());
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn discard_hunk_restores_one_section_and_edit_writes() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("hunk", &git);
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    assert!(raw(&ctx, &project, &["init", "-b", "main"]).status.success());
    project::bind(&ctx, &project).unwrap();
    let lines: Vec<String> = (0..24).map(|i| format!("l{i}")).collect();
    let body = format!("{}\n", lines.join("\n"));
    fs::write(project.join("note.txt"), &body).unwrap();
    commit_file(&ctx, Path::new("note.txt"), &body);
    let mut changed = lines.clone();
    changed[1] = "B".into();
    changed[20] = "I".into();
    fs::write(project.join("note.txt"), format!("{}\n", changed.join("\n"))).unwrap();
    let diff = working_files::diff_work(&ctx, "note.txt", FileStatus::Modified).unwrap();
    let indexes: Vec<u32> = diff
        .lines
        .iter()
        .filter(|line| line.kind == DiffKind::Hunk)
        .filter_map(|line| line.hunk)
        .collect();
    assert!(indexes.len() >= 2, "{:?}", diff.lines);
    working_files::discard_hunk(&ctx, "note.txt", indexes[0]).unwrap();
    let mid = fs::read_to_string(project.join("note.txt")).unwrap();
    assert!(mid.contains("l1\n"), "{mid}");
    assert!(!mid.contains("\nB\n"), "{mid}");
    assert!(mid.contains("I\n"), "{mid}");
    working_files::write_text(&ctx, "note.txt", "a\nb\nc\nhand\n").unwrap();
    assert_eq!(
        fs::read_to_string(project.join("note.txt")).unwrap(),
        "a\nb\nc\nhand\n"
    );
    let read = working_files::read_text(&ctx, "note.txt").unwrap();
    assert!(!read.binary);
    assert_eq!(read.text, "a\nb\nc\nhand\n");
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn adopt_takes_share_only_files_and_cancel_removes_them() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("adopt", &git);
    let project = root.join("project");
    let share = root.join("share.git");
    fs::create_dir_all(&project).unwrap();
    init_bare(&ctx, &share);
    let donor = root.join("donor");
    fs::create_dir_all(&donor).unwrap();
    assert!(raw(&ctx, &donor, &["init", "-b", "main"]).status.success());
    fs::write(donor.join("share-only.txt"), "only-on-share\n").unwrap();
    fs::write(donor.join("note.txt"), "from-share\n").unwrap();
    assert!(raw(&ctx, &donor, &["add", "-A"]).status.success());
    assert!(
        raw(
            &ctx,
            &donor,
            &["-c", "user.name=A", "-c", "user.email=a@b.c", "commit", "-m", "a"]
        )
        .status
        .success()
    );
    assert!(
        raw(
            &ctx,
            &donor,
            &["push", &share.to_string_lossy(), "main:refs/heads/main"]
        )
        .status
        .success()
    );
    fs::write(project.join("note.txt"), "from-machine\n").unwrap();
    project::bind(&ctx, &project).unwrap();
    let mut session = attach::prepare(&ctx, &share.to_string_lossy()).unwrap();
    let done = attach::adopt_missing(&ctx, &mut session).unwrap();
    assert!(!done);
    assert_eq!(
        fs::read_to_string(project.join("share-only.txt")).unwrap(),
        "only-on-share\n"
    );
    assert_eq!(
        fs::read_to_string(project.join("note.txt")).unwrap(),
        "from-machine\n"
    );
    assert!(project.join(".gitonlan").join("attach.json").is_file());
    attach::cancel(&ctx, &session);
    assert!(!project.join("share-only.txt").exists());
    assert_eq!(
        fs::read_to_string(project.join("note.txt")).unwrap(),
        "from-machine\n"
    );
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn attach_then_commit_lists_every_changed_file_in_history() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("attach-hist", &git);
    let project = root.join("project");
    let share = root.join("share.git");
    fs::create_dir_all(&project).unwrap();
    init_bare(&ctx, &share);
    let donor = root.join("donor");
    fs::create_dir_all(&donor).unwrap();
    assert!(raw(&ctx, &donor, &["init", "-b", "main"]).status.success());
    fs::write(donor.join("common.txt"), "share-common\n").unwrap();
    fs::write(donor.join("share-only.txt"), "only-share\n").unwrap();
    assert!(raw(&ctx, &donor, &["add", "-A"]).status.success());
    assert!(
        raw(
            &ctx,
            &donor,
            &["-c", "user.name=A", "-c", "user.email=a@b.c", "commit", "-m", "share"]
        )
        .status
        .success()
    );
    assert!(
        raw(
            &ctx,
            &donor,
            &["push", &share.to_string_lossy(), "main:refs/heads/main"]
        )
        .status
        .success()
    );

    fs::write(project.join("common.txt"), "machine-common\n").unwrap();
    fs::write(project.join("local-only.txt"), "only-machine\n").unwrap();
    project::bind(&ctx, &project).unwrap();
    let mut session = attach::prepare(&ctx, &share.to_string_lossy()).unwrap();
    assert!(!attach::adopt_missing(&ctx, &mut session).unwrap());
    let dirty = working_files::list(&ctx).unwrap();
    assert!(
        dirty.iter().any(|file| file.path == "common.txt"),
        "{dirty:?}"
    );
    assert!(
        dirty.iter().any(|file| file.path == "local-only.txt"),
        "{dirty:?}"
    );
    assert!(
        !dirty.iter().any(|file| file.path == "share-only.txt"),
        "{dirty:?}"
    );

    let report = commit::send(
        &ctx,
        CommitKind::Feature,
        "sau ghép",
        "",
        "",
        "",
        &|| {},
    )
    .unwrap();
    assert!(report.committed);
    attach::complete(&ctx);

    let tip = git::rev_parse(&ctx.git, "HEAD").unwrap();
    let listed: Vec<_> = history::files(&ctx, &tip)
        .unwrap()
        .into_iter()
        .map(|file| file.path)
        .collect();
    assert!(
        listed.iter().any(|path| path == "common.txt"),
        "{listed:?}"
    );
    assert!(
        listed.iter().any(|path| path == "local-only.txt"),
        "{listed:?}"
    );
    let _ = crate::util::remove_dir_force(&root);
}

#[test]
fn merge_commit_history_lists_auto_merged_files() {
    let Some(git) = git_exe() else { return };
    let (root, ctx) = temp_app("merge-hist", &git);
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    project::bind(&ctx, &project).unwrap();
    assert!(raw(&ctx, &project, &["init", "-b", "main"]).status.success());
    fs::write(project.join("auto.txt"), "base\n").unwrap();
    fs::write(project.join("clash.txt"), "base\n").unwrap();
    assert!(raw(&ctx, &project, &["add", "-A"]).status.success());
    assert!(
        raw(
            &ctx,
            &project,
            &["-c", "user.name=A", "-c", "user.email=a@b.c", "commit", "-m", "base"]
        )
        .status
        .success()
    );
    assert!(raw(&ctx, &project, &["branch", "other"]).status.success());
    // Chỉ sửa clash trên main; auto để nguyên để phía other gộp sẵn được.
    fs::write(project.join("clash.txt"), "main-clash\n").unwrap();
    assert!(raw(&ctx, &project, &["add", "-A"]).status.success());
    assert!(
        raw(
            &ctx,
            &project,
            &["-c", "user.name=A", "-c", "user.email=a@b.c", "commit", "-m", "main"]
        )
        .status
        .success()
    );
    assert!(raw(&ctx, &project, &["checkout", "other"]).status.success());
    fs::write(project.join("auto.txt"), "other-side\n").unwrap();
    fs::write(project.join("clash.txt"), "other-clash\n").unwrap();
    assert!(raw(&ctx, &project, &["add", "-A"]).status.success());
    assert!(
        raw(
            &ctx,
            &project,
            &["-c", "user.name=A", "-c", "user.email=a@b.c", "commit", "-m", "other"]
        )
        .status
        .success()
    );
    assert!(raw(&ctx, &project, &["checkout", "main"]).status.success());
    let merged = raw(
        &ctx,
        &project,
        &[
            "-c",
            "user.name=A",
            "-c",
            "user.email=a@b.c",
            "merge",
            "-m",
            "gộp",
            "other",
        ],
    );
    assert!(!merged.status.success(), "expected conflict");
    fs::write(project.join("clash.txt"), "resolved\n").unwrap();
    assert!(raw(&ctx, &project, &["add", "clash.txt"]).status.success());
    assert!(
        raw(
            &ctx,
            &project,
            &["-c", "user.name=A", "-c", "user.email=a@b.c", "commit", "--no-edit"]
        )
        .status
        .success()
    );
    let tip = git::rev_parse(&ctx.git, "HEAD").unwrap();
    let listed: Vec<_> = history::files(&ctx, &tip)
        .unwrap()
        .into_iter()
        .map(|file| file.path)
        .collect();
    assert!(
        listed.iter().any(|path| path == "clash.txt"),
        "{listed:?}"
    );
    assert!(
        listed.iter().any(|path| path == "auto.txt"),
        "auto-merged file must appear in history: {listed:?}"
    );
    let _ = crate::util::remove_dir_force(&root);
}
