// Every command the UI may call. Without this list Tauri lets every window call every command;
// with it each command needs an `allow-…` permission in a file of `capabilities/`. Keep it equal
// to `generate_handler!` in `src/lib.rs` (`tests/capabilities.test.ts` checks).
const COMMANDS: &[&str] = &[
    "read_note",
    "write_note",
    "set_aside_note",
    "note_state",
    "set_pinned",
    "bring_forward",
    "set_color",
    "set_font_size",
    "focus_settings",
    "set_focus_settings",
    "reminders_front",
    "set_reminders_front",
    "new_note_command",
    "open_note_command",
    "open_list_command",
    "open_all_notes",
    "release_note",
    "note_deleted",
    "delete_note",
    "flushed",
    "restore_size",
    "start_capture",
    "capture_frame",
    "capture_choose",
    "capture_cancel",
    "open_capture_settings",
    "shot_image",
    "shot_copy",
    "shot_save",
    "clip_state",
    "clip_switch",
    "clip_set_hotkey",
    "clip_set_paste",
    "clip_list",
    "clip_pick",
    "clip_close",
    "clip_clear",
    "clip_star",
    "clip_favorites_clear",
    "list_notes",
    "refresh_list",
    "would_set_aside",
    "open_releases",
    "open_web",
    "connect",
    "connection",
    "sticky_get",
    "sticky_put",
    "sticky_delete",
    "read_clocks",
    "write_clocks",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run the Tauri build script");
}
