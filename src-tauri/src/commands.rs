//! Tauri commands. All state and system access lives here (Rust); the UI only
//! displays and forwards input. Login links are never logged or returned.

use crate::AppState;
use axnox_switch::claude;
use axnox_switch::store::{self, Account, AccountKind};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, State};

#[derive(Serialize)]
pub struct AccountView {
    id: String,
    name: String,
    kind: AccountKind,
    color: [u8; 3],
    memo: String,
    profile_dir: Option<String>,
    shortcut_name: String,
    /// Profile picture as a data URL (None = show the initial on the color tile).
    avatar: Option<String>,
    last_launched: Option<u64>,
    launch_args: String,
}

#[derive(Serialize)]
pub struct Usage {
    total: u64,
    cache: u64,
}

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

fn avatar_data_url(a: &Account) -> Option<String> {
    let name = a.avatar.as_ref()?;
    let data = std::fs::read(store::avatars_dir().join(name)).ok()?;
    let mime = match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        _ => "image/jpeg",
    };
    Some(format!("data:{mime};base64,{}", b64(&data)))
}

fn remove_avatar_file(a: &Account) {
    if let Some(n) = &a.avatar {
        let _ = std::fs::remove_file(store::avatars_dir().join(n));
    }
}

#[derive(Serialize)]
pub struct StateView {
    accounts: Vec<AccountView>,
    running: Vec<String>,
    shortcut_dir: String,
    shortcut_dir_custom: bool,
    store_path: String,
}

fn view(a: &Account) -> AccountView {
    AccountView {
        id: a.id.clone(),
        name: a.name.clone(),
        kind: a.kind,
        color: a.color,
        memo: a.memo.clone(),
        profile_dir: a.profile_dir.as_ref().map(|p| p.display().to_string()),
        shortcut_name: claude::shortcut_file_name(a),
        avatar: avatar_data_url(a),
        last_launched: a.last_launched,
        launch_args: a.launch_args.clone(),
    }
}

fn shortcut_dir(s: &store::Store) -> PathBuf {
    s.shortcut_dir
        .clone()
        .or_else(dirs_desktop)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn dirs_desktop() -> Option<PathBuf> {
    // Resolves OneDrive-redirected desktops too (SHGetKnownFolderPath).
    axnox_switch::store::desktop_dir()
}

fn account(state: &State<AppState>, id: &str) -> Result<Account, String> {
    state
        .store
        .lock()
        .unwrap()
        .find(id)
        .cloned()
        .ok_or_else(|| "계정을 찾을 수 없습니다.".to_string())
}

fn is_running(state: &State<AppState>, id: &str) -> bool {
    state.running.lock().unwrap().iter().any(|r| r == id)
}

fn save(s: &store::Store) -> Result<(), String> {
    s.save().map_err(|e| format!("목록 저장 실패: {e}"))
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("작업 실패: {e}"))?
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_state(state: State<AppState>) -> StateView {
    let s = state.store.lock().unwrap();
    StateView {
        accounts: s.accounts.iter().map(view).collect(),
        running: state.running.lock().unwrap().clone(),
        shortcut_dir: shortcut_dir(&s).display().to_string(),
        shortcut_dir_custom: s.shortcut_dir.is_some(),
        store_path: store::store_path().display().to_string(),
    }
}

#[tauri::command(rename_all = "snake_case")]
pub fn add_account(
    name: String,
    kind: AccountKind,
    color: [u8; 3],
    memo: String,
    profile_dir: Option<String>,
    state: State<AppState>,
) -> Result<String, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("이름을 입력하세요.".into());
    }
    let mut s = state.store.lock().unwrap();
    let profile_dir = match kind {
        AccountKind::Default => None,
        AccountKind::Profile => Some(match profile_dir.filter(|p| !p.trim().is_empty()) {
            Some(p) => PathBuf::from(p),
            None => store::suggest_profile_dir(&name, &s.accounts),
        }),
    };
    if let Some(dir) = &profile_dir {
        if s.accounts
            .iter()
            .any(|a| a.profile_dir.as_deref().map(|p| store::same_path(p, dir)).unwrap_or(false))
        {
            return Err("다른 계정이 이미 이 프로필 폴더를 씁니다.".into());
        }
        for sub in [dir.join("app"), dir.join(".claude")] {
            std::fs::create_dir_all(&sub).map_err(|e| format!("프로필 폴더 생성 실패: {e}"))?;
        }
    }
    let acc = Account {
        id: store::new_id(),
        name,
        kind,
        color,
        memo: memo.trim().to_string(),
        profile_dir,
        avatar: None,
        last_launched: None,
        launch_args: String::new(),
    };
    let id = acc.id.clone();
    s.accounts.push(acc);
    save(&s)?;
    Ok(id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_account(id: String, name: String, color: [u8; 3], memo: String, state: State<AppState>) -> Result<(), String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("이름은 비워 둘 수 없습니다.".into());
    }
    let mut s = state.store.lock().unwrap();
    let acc = s.accounts.iter_mut().find(|a| a.id == id).ok_or("계정을 찾을 수 없습니다.")?;
    acc.name = name;
    acc.color = color;
    acc.memo = memo;
    save(&s)
}

#[tauri::command(rename_all = "snake_case")]
pub fn delete_account(id: String, delete_folder: bool, state: State<AppState>) -> Result<(), String> {
    if is_running(&state, &id) {
        return Err("실행 중인 계정은 지울 수 없습니다. 먼저 이 계정의 Claude 창을 닫으세요.".into());
    }
    let acc = account(&state, &id)?;
    if delete_folder {
        if let Some(dir) = &acc.profile_dir {
            if dir.exists() {
                std::fs::remove_dir_all(dir).map_err(|e| format!("프로필 폴더 삭제 실패: {e} (목록은 그대로 둡니다)"))?;
            }
        }
    }
    remove_avatar_file(&acc);
    let mut s = state.store.lock().unwrap();
    s.accounts.retain(|a| a.id != id);
    save(&s)
}

#[tauri::command(rename_all = "snake_case")]
pub fn suggest_profile_dir(name: String, state: State<AppState>) -> String {
    let s = state.store.lock().unwrap();
    let name = if name.trim().is_empty() { "새 계정".to_string() } else { name };
    store::suggest_profile_dir(&name, &s.accounts).display().to_string()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn pick_folder(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(picked) = app.dialog().file().blocking_pick_folder() else { return Ok(None) };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// `None` = back to the Desktop.
#[tauri::command(rename_all = "snake_case")]
pub fn set_shortcut_dir(path: Option<String>, state: State<AppState>) -> Result<(), String> {
    let mut s = state.store.lock().unwrap();
    s.shortcut_dir = path.map(PathBuf::from);
    save(&s)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn launch_account(id: String, state: State<'_, AppState>) -> Result<String, String> {
    let acc = account(&state, &id)?;
    let already = is_running(&state, &id);
    blocking(move || {
        claude::launch(&acc)?;
        store::Store::touch(&acc.id);
        Ok(if already {
            format!("{} — 이미 실행 중이라 기존 창을 불렀습니다", acc.name)
        } else {
            format!("{} 실행", acc.name)
        })
    })
    .await
}

/// The URL carries a login code: it is passed straight to Claude.exe and
/// never stored, logged or echoed back.
#[tauri::command(rename_all = "snake_case")]
pub async fn relay_link(id: String, url: String, state: State<'_, AppState>) -> Result<String, String> {
    let acc = account(&state, &id)?;
    let was_running = is_running(&state, &id);
    blocking(move || {
        claude::relay_link(&acc, &url)?;
        Ok(if was_running {
            format!("{} 창으로 로그인 링크를 보냈습니다", acc.name)
        } else {
            format!("{} 창이 꺼져 있어 링크와 함께 새로 열었습니다", acc.name)
        })
    })
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_shortcut(id: String, state: State<'_, AppState>) -> Result<String, String> {
    let acc = account(&state, &id)?;
    let folder = shortcut_dir(&state.store.lock().unwrap());
    blocking(move || {
        let icon = claude::ensure_icon(&store::app_config_dir())?;
        let lnk = claude::create_shortcut(&acc, &folder, &icon)?;
        Ok(format!("바로가기를 만들었습니다: {}", lnk.display()))
    })
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub fn open_profile_folder(id: String, state: State<AppState>) -> Result<(), String> {
    let acc = account(&state, &id)?;
    let dir = acc.profile_dir.ok_or("기본 앱 계정은 프로필 폴더가 없습니다.")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Fallback: copy only the login items of the default app into the profile.
#[tauri::command(rename_all = "snake_case")]
pub async fn import_login(id: String, state: State<'_, AppState>) -> Result<String, String> {
    let acc = account(&state, &id)?;
    if acc.kind != AccountKind::Profile {
        return Err("프로필 계정에만 쓸 수 있습니다.".into());
    }
    blocking(move || {
        let n = claude::import_login_from_default(&acc)?;
        Ok(format!("{} 프로필로 로그인 항목 {n}개를 복사했습니다", acc.name))
    })
    .await
}

// ---------------------------------------------------------------- profile settings

#[tauri::command(rename_all = "snake_case")]
pub fn reorder_accounts(ids: Vec<String>, state: State<AppState>) -> Result<(), String> {
    let mut s = state.store.lock().unwrap();
    let mut next = Vec::with_capacity(s.accounts.len());
    for id in &ids {
        if let Some(a) = s.accounts.iter().find(|a| &a.id == id) {
            next.push(a.clone());
        }
    }
    // Anything the UI did not mention keeps its place at the end.
    for a in &s.accounts {
        if !ids.contains(&a.id) {
            next.push(a.clone());
        }
    }
    s.accounts = next;
    save(&s)
}

#[tauri::command(rename_all = "snake_case")]
pub fn set_launch_args(id: String, args: String, state: State<AppState>) -> Result<(), String> {
    if args.contains('"') || args.to_ascii_lowercase().contains("claude://") {
        return Err("따옴표와 claude:// 링크는 실행 인자에 쓸 수 없습니다.".into());
    }
    let mut s = state.store.lock().unwrap();
    let acc = s.accounts.iter_mut().find(|a| a.id == id).ok_or("계정을 찾을 수 없습니다.")?;
    acc.launch_args = args.trim().to_string();
    save(&s)
}

/// Opens a file dialog and stores a copy of the chosen picture.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_avatar(id: String, app: AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .add_filter("이미지", &["png", "jpg", "jpeg", "webp"])
        .blocking_pick_file();
    let Some(picked) = picked else { return Ok(false) };
    let src = picked.into_path().map_err(|e| e.to_string())?;
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .filter(|e| ["png", "jpg", "jpeg", "webp"].contains(&e.as_str()))
        .ok_or("png, jpg, webp 이미지만 쓸 수 있습니다.")?;
    let size = std::fs::metadata(&src).map_err(|e| e.to_string())?.len();
    if size > 1024 * 1024 {
        return Err("이미지는 1MB 이하만 쓸 수 있습니다.".into());
    }
    let dir = store::avatars_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = format!("{id}-{}.{ext}", store::now_secs());
    std::fs::copy(&src, dir.join(&name)).map_err(|e| format!("이미지 복사 실패: {e}"))?;
    let mut s = state.store.lock().unwrap();
    let acc = s.accounts.iter_mut().find(|a| a.id == id).ok_or("계정을 찾을 수 없습니다.")?;
    remove_avatar_file(acc);
    acc.avatar = Some(name);
    save(&s)?;
    Ok(true)
}

#[tauri::command(rename_all = "snake_case")]
pub fn clear_avatar(id: String, state: State<AppState>) -> Result<(), String> {
    let mut s = state.store.lock().unwrap();
    let acc = s.accounts.iter_mut().find(|a| a.id == id).ok_or("계정을 찾을 수 없습니다.")?;
    remove_avatar_file(acc);
    acc.avatar = None;
    save(&s)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn profile_usage(id: String, state: State<'_, AppState>) -> Result<Usage, String> {
    let acc = account(&state, &id)?;
    let dir = acc.profile_dir.clone().ok_or("기본 앱 계정은 프로필 폴더가 없습니다.")?;
    blocking(move || Ok(Usage { total: claude::dir_size(&dir), cache: claude::cache_size(&acc) })).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn clear_cache(id: String, state: State<'_, AppState>) -> Result<String, String> {
    let acc = account(&state, &id)?;
    if acc.kind != AccountKind::Profile {
        return Err("프로필 계정에만 쓸 수 있습니다.".into());
    }
    if is_running(&state, &id) {
        return Err("이 계정의 Claude 창(트레이 포함)을 먼저 닫으세요.".into());
    }
    blocking(move || {
        let freed = claude::clear_cache(&acc)?;
        Ok(format!("캐시 {}를 비웠습니다", fmt_bytes(freed)))
    })
    .await
}

fn fmt_bytes(n: u64) -> String {
    let n = n as f64;
    if n >= 1073741824.0 {
        format!("{:.1} GB", n / 1073741824.0)
    } else if n >= 1048576.0 {
        format!("{:.1} MB", n / 1048576.0)
    } else {
        format!("{:.0} KB", n / 1024.0)
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn move_profile_dir(id: String, path: String, state: State<'_, AppState>) -> Result<String, String> {
    let acc = account(&state, &id)?;
    let from = acc.profile_dir.clone().ok_or("기본 앱 계정은 프로필 폴더가 없습니다.")?;
    if is_running(&state, &id) {
        return Err("이 계정의 Claude 창(트레이 포함)을 먼저 닫으세요.".into());
    }
    let to = PathBuf::from(&path);
    {
        let s = state.store.lock().unwrap();
        if s.accounts.iter().any(|a| a.id != id && a.profile_dir.as_deref().map(|p| store::same_path(p, &to)).unwrap_or(false)) {
            return Err("다른 계정이 이미 이 폴더를 씁니다.".into());
        }
    }
    if store::same_path(&from, &to) {
        return Ok("같은 폴더입니다".into());
    }
    let (f, t) = (from.clone(), to.clone());
    blocking(move || claude::move_profile(&f, &t)).await?;
    let mut s = state.store.lock().unwrap();
    let a = s.accounts.iter_mut().find(|a| a.id == id).ok_or("계정을 찾을 수 없습니다.")?;
    a.profile_dir = Some(to.clone());
    save(&s)?;
    Ok(format!("프로필 폴더를 옮겼습니다: {}", to.display()))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn stop_account(id: String, state: State<'_, AppState>) -> Result<String, String> {
    let acc = account(&state, &id)?;
    blocking(move || {
        let n = claude::stop(&acc)?;
        Ok(if n == 0 {
            format!("{} — 실행 중인 창이 없습니다", acc.name)
        } else {
            format!("{} 실행을 중지했습니다", acc.name)
        })
    })
    .await
}
