//! Account list persisted as a single JSON file.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    /// The installed app as-is (shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude).
    Default,
    /// Separate app data (--user-data-dir) and Claude Code config (CLAUDE_CONFIG_DIR).
    Profile,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub kind: AccountKind,
    /// sRGB label color.
    pub color: [u8; 3],
    #[serde(default)]
    pub memo: String,
    /// Profile root. Only used for `AccountKind::Profile`.
    #[serde(default)]
    pub profile_dir: Option<PathBuf>,
    /// File name inside `avatars_dir()` (profile picture), if one was chosen.
    #[serde(default)]
    pub avatar: Option<String>,
    /// Unix seconds of the last successful launch.
    #[serde(default)]
    pub last_launched: Option<u64>,
    /// Extra command-line arguments for Claude.exe (profile accounts only).
    #[serde(default)]
    pub launch_args: String,
}

impl Account {
    /// `<profile>\app` — passed as --user-data-dir.
    pub fn app_data_dir(&self) -> Option<PathBuf> {
        self.profile_dir.as_ref().map(|p| p.join("app"))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Store {
    pub accounts: Vec<Account>,
    /// Last folder used for shortcuts (None = Desktop).
    #[serde(default)]
    pub shortcut_dir: Option<PathBuf>,
}

/// Data folders keep the pre-rename name "ClaudeAccountLauncher" so existing
/// accounts, avatars and profiles carry over to AxNox Switch unchanged.
pub fn app_config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("ClaudeAccountLauncher")
}

pub fn default_profiles_root() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("ClaudeAccountLauncher")
        .join("profiles")
}

/// The user's Desktop (follows OneDrive redirection).
pub fn desktop_dir() -> Option<PathBuf> {
    dirs::desktop_dir()
}

pub fn avatars_dir() -> PathBuf {
    app_config_dir().join("avatars")
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn store_path() -> PathBuf {
    app_config_dir().join("accounts.json")
}

pub fn new_id() -> String {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:x}", n)
}

/// Characters that are not allowed in Windows file names are replaced.
pub fn sanitize_file_name(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let s = s.trim_end_matches(['.', ' ']).to_string();
    if s.is_empty() {
        "account".into()
    } else {
        s
    }
}

/// Picks an unused folder under the profiles root for a new account.
pub fn suggest_profile_dir(name: &str, existing: &[Account]) -> PathBuf {
    let root = default_profiles_root();
    let base = sanitize_file_name(name);
    let mut n = 1;
    loop {
        let cand = if n == 1 {
            root.join(&base)
        } else {
            root.join(format!("{base} ({n})"))
        };
        let used = existing
            .iter()
            .any(|a| a.profile_dir.as_deref().map(|p| same_path(p, &cand)).unwrap_or(false));
        if !used && !cand.exists() {
            return cand;
        }
        n += 1;
    }
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase().trim_end_matches('\\')
        == b.to_string_lossy().to_lowercase().trim_end_matches('\\')
}

impl Store {
    pub fn load() -> Store {
        let path = store_path();
        match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| {
                // Keep the broken file instead of silently overwriting it.
                let _ = std::fs::copy(&path, path.with_extension("json.broken"));
                Store::seed()
            }),
            Err(_) => Store::seed(),
        }
    }

    /// First run: the existing account in the installed app.
    fn seed() -> Store {
        Store {
            accounts: vec![Account {
                id: new_id(),
                name: "Noxis".into(),
                kind: AccountKind::Default,
                color: [160, 180, 255],
                memo: String::new(),
                profile_dir: None,
                avatar: None,
                last_launched: None,
                launch_args: String::new(),
            }],
            shortcut_dir: None,
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = store_path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        // Write to a temp file first so a crash never leaves a half-written list.
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &path)
    }

    /// Records a launch time. Reloads from disk so a headless shortcut launch
    /// never overwrites changes made in the window.
    pub fn touch(id: &str) {
        let mut st = Store::load();
        if let Some(a) = st.accounts.iter_mut().find(|a| a.id == id) {
            a.last_launched = Some(now_secs());
            let _ = st.save();
        }
    }

    pub fn find(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }
}
