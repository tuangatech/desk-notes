mod api;
mod color;
mod secrets;
mod state;
mod tray;
mod web;
mod window;

use tauri_plugin_autostart::MacosLauncher;

pub fn run() {
    let app = tauri::Builder::default()
        // Must be the first plugin: a second start only shows the running window.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            window::show(app)
        }))
        // Restores the place while the window is still hidden.
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(window::REMEMBERED)
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        // Used from Rust only, so it need not watch the page for links.
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .manage(api::Api::default())
        .on_window_event(window::handle_event)
        .invoke_handler(tauri::generate_handler![
            state::read_state,
            state::write_state,
            state::set_aside_state,
            window::quit_app,
            window::set_pinned,
            color::paint_window,
            web::open_releases,
            web::open_web,
            api::connect,
            api::connection,
            api::sticky_get,
            api::sticky_put,
            api::sticky_list,
            api::sticky_color,
        ])
        .setup(|app| {
            tray::create(app)?;
            color::paint_saved(app.handle());
            window::show(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start DeskNotes");

    app.run(|_app, _event| {
        // macOS: a click on the Dock icon brings the hidden window back.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = _event {
            window::show(_app);
        }
    });
}
