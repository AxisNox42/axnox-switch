//! AxNox Switch core. The Tauri shell (`src-tauri/`) only exposes
//! these functions as commands.

pub mod claude;
pub mod store;

/// Shows a native message box (used by `--launch` where there is no window).
pub fn message_box(text: &str, error: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK};
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let t = wide(text);
    let c = wide("AxNox Switch");
    let flags = MB_OK | if error { MB_ICONERROR } else { MB_ICONINFORMATION };
    unsafe {
        MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), flags);
    }
}

/// `axnox-switch.exe --launch <id>` (used by shortcuts): starts the
/// account without opening the app window.
pub fn headless_launch(id: &str) {
    let st = store::Store::load();
    let Some(acc) = st.find(id) else {
        message_box("이 바로가기의 계정이 목록에 없습니다. AxNox Switch에서 바로가기를 다시 만드세요.", true);
        return;
    };
    match claude::launch(acc) {
        Ok(()) => store::Store::touch(id),
        Err(e) => message_box(&format!("[{}] 실행 실패\n{}", acc.name, e), true),
    }
}
