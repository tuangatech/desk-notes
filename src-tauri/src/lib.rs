mod api;
mod secrets;
mod state;
mod tray;
mod window;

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
        .manage(api::Api::default())
        .on_window_event(window::handle_event)
        .invoke_handler(tauri::generate_handler![
            state::read_state,
            state::write_state,
            state::set_aside_state,
            window::quit_app,
            api::connect,
            api::connection,
            api::disconnect,
            api::sticky_get,
            api::sticky_put,
        ])
        .setup(|app| {
            tray::create(app)?;
            window::show(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start Sticky Note");

    app.run(|_app, _event| {
        // macOS: a click on the Dock icon brings the hidden window back.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = _event {
            window::show(_app);
        }
    });
}
