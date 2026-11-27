mod commands;

use axnox_switch::{claude, store::Store};
use std::sync::Mutex;
use std::time::Duration;
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

const BG: Color = Color(12, 12, 16, 255);

pub struct AppState {
    pub store: Mutex<Store>,
    /// Ids of accounts whose Claude window is running, refreshed every 2 s.
    pub running: Mutex<Vec<String>>,
}

/// Shows the main window, creating it if needed (off the main thread).
pub fn show_main(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
            return;
        }
        let _ = WebviewWindowBuilder::new(&app, "main", WebviewUrl::App("index.html".into()))
            .title("AxNox Switch")
            .inner_size(1080.0, 680.0)
            .min_inner_size(420.0, 520.0)
            .decorations(false)
            .disable_drag_drop_handler()
            .background_color(BG)
            .center()
            .build();
    });
}

/// Watches claude.exe processes and emits `running` (account ids) on change.
fn start_running_monitor(app: AppHandle) {
    std::thread::spawn(move || {
        let Ok(mut sys) = sysinfo::System::new() else { return };
        loop {
            let lines = claude::claude_command_lines(&mut sys);
            let state = app.state::<AppState>();
            let ids: Vec<String> = state
                .store
                .lock()
                .unwrap()
                .accounts
                .iter()
                .filter(|a| claude::is_running(a, &lines))
                .map(|a| a.id.clone())
                .collect();
            let changed = {
                let mut r = state.running.lock().unwrap();
                let changed = *r != ids;
                *r = ids.clone();
                changed
            };
            if changed {
                let _ = app.emit("running", ids);
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let store = Store::load();
            // First run: write the seeded list so the JSON file exists.
            if !axnox_switch::store::store_path().exists() {
                let _ = store.save();
            }
            app.manage(AppState { store: Mutex::new(store), running: Mutex::new(Vec::new()) });
            start_running_monitor(app.handle().clone());
            show_main(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::add_account,
            commands::update_account,
            commands::delete_account,
            commands::suggest_profile_dir,
            commands::pick_folder,
            commands::set_shortcut_dir,
            commands::launch_account,
            commands::relay_link,
            commands::create_shortcut,
            commands::open_profile_folder,
            commands::import_login,
            commands::stop_account,
            commands::reorder_accounts,
            commands::set_launch_args,
            commands::set_avatar,
            commands::clear_avatar,
            commands::profile_usage,
            commands::clear_cache,
            commands::move_profile_dir,
        ])
        .run(tauri::generate_context!())
        .expect("error while running AxNox Switch");
}
