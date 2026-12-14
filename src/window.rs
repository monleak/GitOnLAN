use crate::error::AppError;
use crate::services::attach;
use crate::session::{self, Session};

pub fn open(app: &tauri::App, session: &Session) -> Result<(), AppError> {
    let dir = session.ctx.paths.data.join("webview");
    std::fs::create_dir_all(&dir)?;
    let window = tauri::WebviewWindowBuilder::new(
        app,
        "main",
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title(title(session))
    .inner_size(1100.0, 720.0)
    .min_inner_size(880.0, 460.0)
    .center()
    .decorations(false)
    .resizable(true)
    .shadow(true)
    .visible(true)
    .background_color(tauri::window::Color(0xfc, 0xfd, 0xfc, 255))
    .data_directory(dir)
    .build()
    .map_err(|err| AppError::Message(err.to_string()))?;
    let saved = session.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { .. } = event {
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
    let Some(path) = session.ctx.git.project() else {
        return "GitOnLAN".into();
    };
    match path.file_name().and_then(|name| name.to_str()) {
        Some(name) if !name.is_empty() => format!("GitOnLAN — {name}"),
        _ => "GitOnLAN".into(),
    }
}
