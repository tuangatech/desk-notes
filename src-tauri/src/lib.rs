mod api;
mod audio;
mod capture;
mod clip;
mod clocks;
mod color;
mod disk;
mod favorites;
mod gamut;
mod gifenc;
#[cfg(target_os = "macos")]
mod mac_menu;
mod mp4enc;
// Used on macOS only; built everywhere so its tests run everywhere.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod drag;
mod edge;
mod notes;
mod notes_list;
mod old_name;
mod pace;
mod pasteboard;
mod places;
#[allow(dead_code)]
mod rec;
mod rec_full;
mod rec_pointer;
mod recorder;
mod restore;
mod saved;
mod secrets;
mod settings;
mod shot;
mod snap;
mod snapping;
mod state;
mod tray;
mod tray_menu;
mod update;
mod web;
mod windows;

use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;

pub fn run() {
    let app = tauri::Builder::default()
        // Must be the first plugin: a second start only brings the notes forward.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            windows::show_all(app)
        }))
        // Restores the place of each window while it is still hidden.
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(windows::REMEMBERED)
                // The picker and the editors are made afresh each time, over a screen.
                .with_filter(|label| {
                    !label.starts_with(capture::PICKER_PREFIX)
                        && label != clip::LABEL
                        && !label.starts_with(shot::PREFIX)
                        && !label.starts_with(rec::PREFIX)
                        && label != tray_menu::LABEL
                })
                .build(),
        )
        // The picture editor's Copy and Save…: used from Rust only, no page may call them.
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        // Clipboard history's hotkey: used from Rust only, and taken only while the list is on.
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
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
        .manage(windows::Flush::default())
        .manage(restore::Restore::default())
        .manage(capture::Shots::default())
        .manage(clip::Clip::default())
        .manage(rec::Rec::default())
        .manage(saved::Files::default())
        .manage(update::Update::default())
        .on_window_event(windows::handle_event)
        .invoke_handler(tauri::generate_handler![
            state::read_note,
            edge::edge_begin,
            edge::edge_resize,
            state::write_note,
            state::set_aside_note,
            windows::note_state,
            windows::delete_offered,
            windows::set_pinned,
            windows::bring_forward,
            windows::set_color,
            windows::set_font_size,
            windows::focus_settings,
            windows::set_focus_settings,
            windows::reminders_front,
            windows::set_reminders_front,
            windows::new_note_command,
            windows::open_note_command,
            windows::open_list_command,
            windows::open_all_notes,
            windows::release_note,
            windows::note_deleted,
            windows::delete_note,
            windows::flushed,
            restore::restore_size,
            capture::start_capture,
            capture::capture_frame,
            capture::capture_choose,
            capture::capture_cancel,
            capture::open_capture_settings,
            rec::rec_open,
            rec::rec_status,
            rec::rec_set,
            rec::rec_screen,
            rec::rec_dismiss,
            rec::rec_move,
            rec::rec_resize,
            rec::rec_start,
            rec::rec_pause,
            rec::rec_resume,
            rec::rec_stop,
            rec::rec_close,
            shot::shot_image,
            shot::shot_copy,
            shot::shot_save,
            saved::saved_open,
            saved::saved_show,
            update::update_offer,
            update::update_open,
            update::update_dismiss,
            tray_menu::tray_menu_pick,
            tray_menu::tray_menu_close,
            clip::clip_state,
            clip::clip_switch,
            clip::clip_set_hotkey,
            clip::clip_set_paste,
            clip::clip_list,
            clip::clip_pick,
            clip::clip_open,
            clip::clip_close,
            clip::clip_clear,
            clip::clip_star,
            clip::clip_favorites_clear,
            notes_list::list_notes,
            notes_list::refresh_list,
            notes_list::would_set_aside,
            web::open_releases,
            web::open_web,
            api::connect,
            api::connection,
            api::sticky_get,
            api::sticky_put,
            api::sticky_delete,
            clocks::read_clocks,
            clocks::write_clocks,
        ])
        .setup(|app| {
            let handle = app.handle();
            let store = settings::Store::load(handle);
            app.manage(api::Api::new(store.client_id(handle)));
            app.manage(store);
            app.manage(notes_list::load(handle));
            app.manage(clocks::load(handle));
            tray::create(app)?;
            #[cfg(target_os = "macos")]
            mac_menu::show_menu_icons();
            old_name::keep_start_at_login(handle);
            windows::start(handle);
            clip::load_favorites(handle);
            rec::sweep_leftovers();
            #[cfg(debug_assertions)]
            recorder::debug_from_env(handle);
            clip::start(handle);
            update::start(handle);
            if clip::available()
                && settings::store(handle).get().clipboard_history
                && let Err(error) = clip::set_enabled(handle, true)
            {
                eprintln!("clipboard history: {error}");
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start Desktop Toolkit");

    app.run(|app, event| match event {
        // The tray keeps the app alive when every window is closed.
        tauri::RunEvent::ExitRequested { api, code, .. } if code.is_none() => api.prevent_exit(),
        // Quit: the windows are still there, so their places are kept as they are now.
        tauri::RunEvent::ExitRequested { .. } => places::save(app),
        tauri::RunEvent::Exit => {
            // A shutdown does not go through Quit.
            // A recording is thrown away, as spec 19.2 says.
            app.state::<rec::Rec>().discard();
            clocks::pause(app, None);
            clocks::save_now(app);
            settings::store(app).save(app);
        }
        // macOS: a click on the Dock icon brings the notes back.
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Reopen { .. } => windows::show_all(app),
        _ => {
            let _ = app;
        }
    });
}
