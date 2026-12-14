mod commands;
mod ctx;
mod error;
mod git;
mod l10n;
mod log;
mod model;
mod paths;
mod services;
mod session;
mod shell;
mod util;
mod window;

use std::path::Path;
use std::sync::Arc;

pub use ctx::Ctx;
pub use error::AppError;

pub fn start() {
    let exe = std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("GitOnLAN.exe"));
    if let Err(err) = run(&exe) {
        let lang = model::Language::parse(
            &services::settings::load(&paths::AppPaths::from_exe(&exe)).language,
        );
        let text = err.to_string();
        if text.to_lowercase().contains("webview") {
            shell::error_box(&l10n::Strings::load(lang).get("err.no_webview"));
        } else {
            shell::error_box(&text);
        }
    }
}

fn run(exe: &Path) -> Result<(), AppError> {
    let paths = paths::AppPaths::from_exe(exe);
    paths.ensure_dirs().map_err(|_| AppError::DataNotWritable)?;
    util::write_gitconfig(&paths)?;
    let log = log::Logger::new(paths.log_file.clone());
    let log_for_panic = log.clone();
    std::panic::set_hook(Box::new(move |info| {
        log_for_panic.line(&format!("panic: {info}"));
    }));

    let settings = services::settings::load(&paths);
    let lang = model::Language::parse(&settings.language);
    if !util::acquire_app_mutex(&paths.root) {
        shell::error_box(&l10n::Strings::load(lang).get("app.already_open"));
        return Ok(());
    }
    if !shell::webview2_installed() {
        shell::error_box(&l10n::Strings::load(lang).get("err.no_webview"));
        return Ok(());
    }

    let machine = util::computer_name();
    let git = git::GitRunner::new(&paths, log.clone());
    let ctx = Arc::new(Ctx {
        paths,
        settings: std::sync::Mutex::new(settings),
        project: std::sync::Mutex::new(services::project::ProjectConfig::default()),
        git,
        log,
        machine,
        busy: std::sync::atomic::AtomicBool::new(false),
        cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    });
    services::settings::prune_recent(&ctx);
    let app = session::Session::open(ctx);

    tauri::Builder::default()
        .manage(app)
        .invoke_handler(tauri::generate_handler![
            commands::snapshot,
            commands::check_app_update,
            commands::open_app_release,
            commands::set_language,
            commands::set_author,
            commands::remove_author,
            commands::pick_folder,
            commands::pick_share,
            commands::open_project,
            commands::rename_main,
            commands::work_diff,
            commands::project_children,
            commands::project_search,
            commands::ignored_rules,
            commands::stop_sending,
            commands::send_path_again,
            commands::stop_paths,
            commands::restore_paths,
            commands::read_work_file,
            commands::write_work_file,
            commands::discard_hunk,
            commands::discard_file,
            commands::discard_all,
            commands::preview_message,
            commands::send_commit,
            commands::push_shares,
            commands::share_history,
            commands::load_history,
            commands::history_files,
            commands::history_diff,
            commands::revert_commit,
            commands::probe,
            commands::add_share,
            commands::remove_share,
            commands::preview_pull,
            commands::pull_sources,
            commands::pull_diff,
            commands::apply_pull,
            commands::prepare_attach,
            commands::resume_attach,
            commands::attach_diff,
            commands::set_attach,
            commands::adopt_attach,
            commands::finish_attach,
            commands::apply_attach,
            commands::cancel_attach,
            commands::cancel_work,
            commands::seed_share,
            commands::update_older,
            commands::plan_overwrite,
            commands::run_overwrite,
            commands::load_branches,
            commands::create_branch,
            commands::switch_branch,
            commands::merge_branch,
            commands::gate_reply,
            commands::lock_watch,
            commands::break_lock,
            commands::create_first,
            commands::conflict_files,
            commands::conflict_diff,
            commands::resolve_conflict,
        ])
        .setup(|app| {
            use tauri::Manager;
            let session = app.state::<session::Session>().inner().clone();
            if let Err(err) = window::open(app, &session) {
                return Err(Box::new(std::io::Error::other(err.to_string())));
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .map_err(|err| AppError::Message(err.to_string()))?;
    Ok(())
}
