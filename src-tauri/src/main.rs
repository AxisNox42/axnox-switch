#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Shortcuts call `--launch <id>`: start that account and exit, no window
    // and no single-instance check (several shortcuts may fire at once).
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--launch") {
        match args.get(i + 1) {
            Some(id) => axnox_switch::headless_launch(id),
            None => axnox_switch::message_box("--launch 뒤에 계정 ID가 필요합니다.", true),
        }
        return;
    }
    axnox_switch_app::run();
}
