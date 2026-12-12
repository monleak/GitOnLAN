use crate::error::AppError;
use crate::services::attach;
use crate::services::settings::{self, WindowSettings};
use crate::session::{self, Session};

pub fn open(app: &tauri::App, session: &Session) -> Result<(), AppError> {
    let dir = session.ctx.paths.data.join("webview");
    std::fs::create_dir_all(&dir)?;
    let settings = session.ctx.read_settings().window;
    let width = (settings.width.max(880)) as f64;
    let height = (settings.height.max(460)) as f64;
    let mut builder =
        tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into()))
            .title(title(session))
            .inner_size(width, height)
            .min_inner_size(880.0, 460.0)
            .decorations(false)
            .resizable(true)
            .shadow(true)
            .visible(true)
            .background_color(tauri::window::Color(0xfc, 0xfd, 0xfc, 255))
            .data_directory(dir);
    if settings.maximized {
        builder = builder.maximized(true);
    } else if settings.x != i32::MIN && settings.y != i32::MIN {
        builder = builder.position(settings.x as f64, settings.y as f64);
    } else {
        builder = builder.center();
    }
    let window = builder
        .build()
        .map_err(|err| AppError::Message(err.to_string()))?;
    let saved = session.clone();
    let watch = window.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { .. } = event {
            save_bounds(&saved, &watch);
            if let Some(pending) = session::take_attach(&saved) {
                attach::cancel(&saved.ctx, &pending);
            }
        }
    });
    if let Err(err) = open_menu(app, &window, &session.ctx.paths.data.join("webview-menu")) {
        session.ctx.log.line(&format!("menu window {err}"));
    }
    Ok(())
}

/// Cửa sổ thẻ nổi, owned bởi cửa sổ chính, nên thẻ có thể nằm ngoài khung app.
/// WebView2 khoá `data\webview` cho environment của cửa sổ chính, nên thẻ dùng thư mục riêng trong `data\`.
fn open_menu(
    app: &tauri::App,
    owner: &tauri::WebviewWindow,
    dir: &std::path::Path,
) -> Result<(), AppError> {
    std::fs::create_dir_all(dir)?;
    let built =
        tauri::WebviewWindowBuilder::new(app, "menu", tauri::WebviewUrl::App("index.html".into()))
            .title("GitOnLAN")
            .inner_size(16.0, 16.0)
            .decorations(false)
            .resizable(false)
            .shadow(false)
            .transparent(true)
            .skip_taskbar(true)
            .visible(false)
            .focused(false)
            .background_color(tauri::window::Color(0, 0, 0, 0))
            .data_directory(dir.to_path_buf())
            .owner(owner)
            .map_err(|err| AppError::Message(err.to_string()))?;
    let menu = built
        .build()
        .map_err(|err| AppError::Message(err.to_string()))?;
    let hide = menu.clone();
    menu.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = hide.hide();
        }
    });
    Ok(())
}

fn title(session: &Session) -> String {
    let path = session
        .ctx
        .git
        .project()
        .or_else(|| session.ctx.project_path());
    let Some(path) = path else {
        return "GitOnLAN".into();
    };
    match path.file_name().and_then(|name| name.to_str()) {
        Some(name) if !name.is_empty() => format!("GitOnLAN — {name}"),
        _ => "GitOnLAN".into(),
    }
}

fn save_bounds(session: &Session, window: &tauri::WebviewWindow) {
    let maximized = window.is_maximized().unwrap_or(false);
    let scale = window.scale_factor().unwrap_or(1.0).max(0.01);
    let Ok(pos) = window.outer_position() else {
        return;
    };
    let Ok(size) = window.inner_size() else {
        return;
    };
    let current = session.ctx.read_settings().window;
    let (x, y, width, height) = if maximized {
        (current.x, current.y, current.width, current.height)
    } else {
        (
            (pos.x as f64 / scale).round() as i32,
            (pos.y as f64 / scale).round() as i32,
            (size.width as f64 / scale).round() as i32,
            (size.height as f64 / scale).round() as i32,
        )
    };
    settings::set_window(
        &session.ctx,
        WindowSettings {
            x,
            y,
            width: width.max(880),
            height: height.max(460),
            maximized,
            split: current.split,
        },
    );
}
