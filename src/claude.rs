//! Everything that touches the Claude desktop app: locating it, launching it,
//! relaying claude:// links, shortcuts and the login-import fallback.
//!
//! Rule: login links, cookies and tokens are never written to logs or the UI.

use crate::store::{sanitize_file_name, Account, AccountKind};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const PACKAGE_NAME: &str = "Claude";
pub const APPS_FOLDER_ID: &str = r"shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;

/// Runs a PowerShell script hidden. Values are passed via environment
/// variables so nothing needs quoting inside the script.
fn powershell(script: &str, env: &[(&str, &str)]) -> Result<String, String> {
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd.output().map_err(|e| format!("PowerShell 실행 실패: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let first = err.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
        return Err(format!("PowerShell 오류: {first}"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Asks Get-AppxPackage for the current install folder every time, so an
/// app update (new version folder) never breaks launching.
pub fn install_location() -> Result<PathBuf, String> {
    let s = powershell(
        "[Console]::OutputEncoding=[Text.Encoding]::UTF8; \
         (Get-AppxPackage -Name $env:CAL_PKG | Sort-Object Version -Descending | Select-Object -First 1).InstallLocation",
        &[("CAL_PKG", PACKAGE_NAME)],
    )?;
    if s.is_empty() {
        return Err("Claude 앱(MSIX)이 설치되어 있지 않습니다.".into());
    }
    Ok(PathBuf::from(s))
}

pub fn claude_exe() -> Result<PathBuf, String> {
    let loc = install_location()?;
    let exe = loc.join("app").join("Claude.exe");
    if exe.exists() {
        Ok(exe)
    } else {
        Err(format!("Claude.exe를 찾지 못했습니다: {}", exe.display()))
    }
}

/// Opens a path/URL through the shell (like double-clicking it).
fn shell_open(target: &str, args: Option<&str>) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let op = wide("open");
    let file = wide(target);
    let params = args.map(wide);
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            params.as_ref().map(|p| p.as_ptr()).unwrap_or(std::ptr::null()),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if (r as isize) > 32 {
        Ok(())
    } else {
        Err(format!("셸 실행 실패 (코드 {})", r as isize))
    }
}

fn ensure_profile_dirs(acc: &Account) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let root = acc
        .profile_dir
        .clone()
        .ok_or_else(|| "프로필 폴더가 지정되지 않았습니다.".to_string())?;
    let app = root.join("app");
    let cfg = root.join(".claude");
    for d in [&root, &app, &cfg] {
        std::fs::create_dir_all(d).map_err(|e| format!("폴더 생성 실패 {}: {e}", d.display()))?;
    }
    Ok((root, app, cfg))
}

/// Starts Claude.exe for a profile, optionally handing it a claude:// URL.
fn spawn_profile(acc: &Account, url: Option<&str>) -> Result<(), String> {
    let (root, app, cfg) = ensure_profile_dirs(acc)?;
    let exe = claude_exe()?;
    let mut cmd = Command::new(&exe);
    cmd.arg(format!("--user-data-dir={}", app.display()));
    cmd.args(acc.launch_args.split_whitespace());
    if let Some(u) = url {
        cmd.arg(u);
    }
    cmd.env("CLAUDE_CONFIG_DIR", &cfg)
        .current_dir(&root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED_PROCESS);
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Claude 실행 실패: {e}"))
}

pub fn launch(acc: &Account) -> Result<(), String> {
    match acc.kind {
        AccountKind::Default => shell_open("explorer.exe", Some(APPS_FOLDER_ID)),
        AccountKind::Profile => spawn_profile(acc, None),
    }
}

/// Relays a claude:// login link to the account's window. For a profile the
/// same --user-data-dir makes Electron hand the URL to the running instance.
/// The URL holds a login code: it is never logged or echoed back.
pub fn relay_link(acc: &Account, url: &str) -> Result<(), String> {
    let url = url.trim();
    if !url.to_ascii_lowercase().starts_with("claude://") {
        return Err("claude:// 로 시작하는 링크만 전달할 수 있습니다.".into());
    }
    if url.chars().any(|c| c.is_whitespace() || c == '"') {
        return Err("링크에 공백이나 따옴표가 들어 있습니다. 링크만 정확히 붙여 넣으세요.".into());
    }
    match acc.kind {
        // The protocol is registered to the packaged app, so the shell routes it there.
        AccountKind::Default => shell_open(url, None),
        AccountKind::Profile => spawn_profile(acc, Some(url)),
    }
}

/// Path the default (packaged) app uses for its data.
pub fn default_app_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_default()
        .join("Claude-Data")
        .join("claude_pzs8sxrjxfjjc")
}

// ---------------------------------------------------------------- running state

/// Lower-cased command lines of all claude.exe processes.
pub fn claude_command_lines(sys: &mut sysinfo::System) -> Vec<String> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    sys.processes()
        .values()
        .filter(|p| p.name().to_string_lossy().eq_ignore_ascii_case("claude.exe"))
        .map(|p| {
            p.cmd()
                .iter()
                .map(|s| s.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        })
        .collect()
}

/// True when some claude.exe uses exactly this data folder.
fn uses_dir(cmdlines: &[String], dir: &Path) -> bool {
    let needle = dir.to_string_lossy().to_lowercase();
    let needle = needle.trim_end_matches('\\');
    cmdlines.iter().any(|line| {
        let mut start = 0;
        while let Some(i) = line[start..].find(needle) {
            let end = start + i + needle.len();
            // Must end the path: avoid "...\app" matching "...\app2".
            match line[end..].chars().next() {
                None | Some('"') | Some(' ') | Some('\\') => return true,
                _ => start = end,
            }
        }
        false
    })
}

pub fn is_running(acc: &Account, cmdlines: &[String]) -> bool {
    match acc.kind {
        AccountKind::Default => uses_dir(cmdlines, &default_app_data_dir()),
        AccountKind::Profile => acc
            .app_data_dir()
            .map(|d| uses_dir(cmdlines, &d))
            .unwrap_or(false),
    }
}

// ---------------------------------------------------------------- shortcuts

/// Writes the AxNox-themed launcher icon next to the account list so shortcuts
/// keep their icon wherever the exe or the Claude install moves.
pub fn ensure_icon(dir: &Path) -> Result<PathBuf, String> {
    const ICO: &[u8] = include_bytes!("../src-tauri/icons/icon.ico");
    let ico = dir.join("axnox-claude.ico");
    if std::fs::read(&ico).map(|d| d == ICO).unwrap_or(false) {
        return Ok(ico);
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(&ico, ICO).map_err(|e| format!("아이콘 저장 실패: {e}"))?;
    Ok(ico)
}

pub fn shortcut_file_name(acc: &Account) -> String {
    format!("Claude ({}).lnk", sanitize_file_name(&acc.name))
}

/// Creates "Claude (name).lnk". Profiles go through this launcher
/// (`--launch <id>`) so the exe path is looked up fresh on every start.
pub fn create_shortcut(acc: &Account, folder: &Path, icon: &Path) -> Result<PathBuf, String> {
    let lnk = folder.join(shortcut_file_name(acc));
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let (target, args, wd) = match acc.kind {
        AccountKind::Default => (
            PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into())).join("explorer.exe"),
            APPS_FOLDER_ID.to_string(),
            String::new(),
        ),
        AccountKind::Profile => (
            me.clone(),
            format!("--launch {}", acc.id),
            acc.profile_dir.as_ref().map(|p| p.display().to_string()).unwrap_or_default(),
        ),
    };
    let desc = if acc.memo.trim().is_empty() {
        format!("Claude - {}", acc.name)
    } else {
        format!("Claude - {} ({})", acc.name, acc.memo.trim())
    };
    let desc: String = desc.chars().take(250).collect();
    powershell(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:CAL_LNK); \
         $s.TargetPath=$env:CAL_TARGET; $s.Arguments=$env:CAL_ARGS; \
         if ($env:CAL_WD) { $s.WorkingDirectory=$env:CAL_WD }; \
         $s.IconLocation=$env:CAL_ICON + ',0'; $s.Description=$env:CAL_DESC; $s.Save()",
        &[
            ("CAL_LNK", &lnk.to_string_lossy()),
            ("CAL_TARGET", &target.to_string_lossy()),
            ("CAL_ARGS", &args),
            ("CAL_WD", &wd),
            ("CAL_ICON", &icon.to_string_lossy()),
            ("CAL_DESC", &desc),
        ],
    )?;
    Ok(lnk)
}

// ---------------------------------------------------------------- login import (fallback)

/// Items that hold the login session. Copying the whole data folder (~11 GB)
/// is never done. Contents are copied byte-for-byte and never read or shown.
pub const LOGIN_ITEMS: &[&str] = &[
    "Network",
    "Local Storage",
    "Session Storage",
    "IndexedDB",
    "Local State",
    "Preferences",
];

fn copy_recursive(src: &Path, dst: &Path) -> std::io::Result<u64> {
    if src.is_dir() {
        std::fs::create_dir_all(dst)?;
        let mut n = 0;
        for e in std::fs::read_dir(src)? {
            let e = e?;
            n += copy_recursive(&e.path(), &dst.join(e.file_name()))?;
        }
        Ok(n)
    } else {
        std::fs::copy(src, dst)?;
        Ok(1)
    }
}

/// Copies the default app's login files into the profile. Both apps must be
/// closed (the cookie database is locked while running).
pub fn import_login_from_default(acc: &Account) -> Result<usize, String> {
    // Check fresh, not from a cached list: copying a locked/live cookie DB corrupts it.
    let mut sys = sysinfo::System::new().map_err(|_| "프로세스 목록을 읽지 못했습니다.".to_string())?;
    let lines = claude_command_lines(&mut sys);
    let default_on = uses_dir(&lines, &default_app_data_dir())
        || lines.iter().any(|l| l.contains(r"\windowsapps\claude_") && !l.contains("--user-data-dir"));
    if default_on || is_running(acc, &lines) {
        return Err("기본 앱과 이 프로필의 Claude 창을 모두 닫으세요 (트레이 아이콘 포함).".into());
    }
    let (_, app, _) = ensure_profile_dirs(acc)?;
    let src = default_app_data_dir();
    if !src.is_dir() {
        return Err(format!("기본 앱 데이터 폴더가 없습니다: {}", src.display()));
    }
    let mut copied = 0;
    for item in LOGIN_ITEMS {
        let s = src.join(item);
        if !s.exists() {
            continue;
        }
        let d = app.join(item);
        if d.is_dir() {
            std::fs::remove_dir_all(&d).map_err(|e| format!("{item} 정리 실패: {e}"))?;
        }
        copy_recursive(&s, &d).map_err(|e| format!("{item} 복사 실패: {e}"))?;
        copied += 1;
    }
    Ok(copied)
}

// ---------------------------------------------------------------- profile size / cache / move

/// Total size of a folder in bytes (symlinks are not followed).
pub fn dir_size(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return 0 };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    std::fs::read_dir(path)
        .map(|rd| rd.flatten().map(|e| dir_size(&e.path())).sum())
        .unwrap_or(0)
}

/// Re-creatable Chromium caches inside the profile's `app` folder. Login
/// items (see LOGIN_ITEMS) are never listed here.
pub const CACHE_ITEMS: &[&str] = &[
    "Cache",
    "Code Cache",
    "GPUCache",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
    "Service Worker/CacheStorage",
    "Service Worker/ScriptCache",
];

fn cache_paths(acc: &Account) -> Vec<PathBuf> {
    let Some(app) = acc.app_data_dir() else { return Vec::new() };
    CACHE_ITEMS.iter().map(|i| app.join(i)).filter(|p| p.exists()).collect()
}

pub fn cache_size(acc: &Account) -> u64 {
    cache_paths(acc).iter().map(|p| dir_size(p)).sum()
}

/// Deletes the caches and returns the freed bytes.
pub fn clear_cache(acc: &Account) -> Result<u64, String> {
    let mut freed = 0;
    for p in cache_paths(acc) {
        let n = dir_size(&p);
        std::fs::remove_dir_all(&p).map_err(|e| format!("{} 삭제 실패: {e}", p.display()))?;
        freed += n;
    }
    Ok(freed)
}

/// Moves a profile folder (login included) to a new place.
pub fn move_profile(from: &Path, to: &Path) -> Result<(), String> {
    if !from.exists() {
        std::fs::create_dir_all(to).map_err(|e| format!("폴더 생성 실패: {e}"))?;
        return Ok(());
    }
    if to.exists() && std::fs::read_dir(to).map(|mut r| r.next().is_some()).unwrap_or(false) {
        return Err("대상 폴더가 비어 있지 않습니다. 빈 폴더나 새 위치를 고르세요.".into());
    }
    if to.starts_with(from) {
        return Err("현재 프로필 폴더 안으로는 옮길 수 없습니다.".into());
    }
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("폴더 생성 실패: {e}"))?;
    }
    if to.exists() {
        let _ = std::fs::remove_dir(to);
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    // Different drive: copy, then remove the old one only if the copy succeeded.
    copy_recursive(from, to).map_err(|e| format!("복사 실패: {e} (원본은 그대로 둡니다)"))?;
    std::fs::remove_dir_all(from).map_err(|e| format!("옮겼지만 원본 삭제 실패: {e}"))?;
    Ok(())
}

// ---------------------------------------------------------------- stop

/// Kills every claude.exe process that belongs to this account (main process,
/// helpers and the tray). Returns how many processes were asked to end.
pub fn stop(acc: &Account) -> Result<usize, String> {
    let dir = match acc.kind {
        AccountKind::Default => default_app_data_dir(),
        AccountKind::Profile => acc.app_data_dir().ok_or("프로필 폴더가 지정되지 않았습니다.")?,
    };
    let mut sys = sysinfo::System::new().map_err(|e| format!("프로세스 조회 실패: {e}"))?;
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    let mut n = 0;
    for p in sys.processes().values() {
        if !p.name().to_string_lossy().eq_ignore_ascii_case("claude.exe") {
            continue;
        }
        let line = p
            .cmd()
            .iter()
            .map(|s| s.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        if uses_dir(&[line], &dir) && p.kill() {
            n += 1;
        }
    }
    Ok(n)
}
