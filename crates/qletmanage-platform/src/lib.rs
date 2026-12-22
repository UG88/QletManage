use directories::ProjectDirs;
use qletmanage_core::{QletError, Result};
use std::path::PathBuf;

const KEYRING_SERVICE: &str = "QletManage";

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub default_staging_dir: PathBuf,
    pub db_path: PathBuf,
}

impl AppPaths {
    pub fn discover() -> Result<Self> {
        let proj = ProjectDirs::from("dev", "qletmanage", "QletManage").ok_or_else(|| {
            QletError::Platform("Unable to determine OS application directories".to_string())
        })?;

        let config_dir = proj.config_dir().to_path_buf();
        let data_dir = proj.data_local_dir().to_path_buf();
        let cache_dir = proj.cache_dir().to_path_buf();
        let default_staging_dir = data_dir.join("staging");
        let db_path = data_dir.join("qletmanage.sqlite");

        std::fs::create_dir_all(&config_dir)?;
        std::fs::create_dir_all(&data_dir)?;
        std::fs::create_dir_all(&cache_dir)?;
        std::fs::create_dir_all(&default_staging_dir)?;

        Ok(Self {
            config_dir,
            data_dir,
            cache_dir,
            default_staging_dir,
            db_path,
        })
    }
}

pub struct CredentialStore;

impl CredentialStore {
    pub fn set_github_token(account_id: &str, token: &str) -> Result<()> {
        let key = format!("github_token:{account_id}");
        let entry = keyring::Entry::new(KEYRING_SERVICE, &key)
            .map_err(|e| QletError::Platform(format!("Keyring init failed: {e}")))?;
        entry
            .set_password(token)
            .map_err(|e| QletError::Platform(format!("Keyring write failed: {e}")))
    }

    pub fn get_github_token(account_id: &str) -> Result<Option<String>> {
        let key = format!("github_token:{account_id}");
        let entry = keyring::Entry::new(KEYRING_SERVICE, &key)
            .map_err(|e| QletError::Platform(format!("Keyring init failed: {e}")))?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(QletError::Platform(format!("Keyring read failed: {e}"))),
        }
    }

    pub fn delete_github_token(account_id: &str) -> Result<()> {
        let key = format!("github_token:{account_id}");
        let entry = keyring::Entry::new(KEYRING_SERVICE, &key)
            .map_err(|e| QletError::Platform(format!("Keyring init failed: {e}")))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(QletError::Platform(format!("Keyring delete failed: {e}"))),
        }
    }

    pub fn set_virustotal_key(api_key: &str) -> Result<()> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, "virustotal_api_key")
            .map_err(|e| QletError::Platform(format!("Keyring init failed: {e}")))?;
        entry
            .set_password(api_key)
            .map_err(|e| QletError::Platform(format!("Keyring write failed: {e}")))
    }

    pub fn get_virustotal_key() -> Result<Option<String>> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, "virustotal_api_key")
            .map_err(|e| QletError::Platform(format!("Keyring init failed: {e}")))?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(QletError::Platform(format!("Keyring read failed: {e}"))),
        }
    }

    pub fn delete_virustotal_key() -> Result<()> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, "virustotal_api_key")
            .map_err(|e| QletError::Platform(format!("Keyring init failed: {e}")))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(QletError::Platform(format!("Keyring delete failed: {e}"))),
        }
    }

    /// Attempts to read an already-authenticated GitHub token from `gh auth token`
    /// or `git credential fill` (Git Credential Manager) without prompting.
    pub fn import_github_token_from_cli() -> Option<String> {
        #[cfg(windows)]
        use std::os::windows::process::CommandExt;
        use std::io::Write;
        use std::process::{Command, Stdio};

        let mut gh = Command::new("gh");
        gh.args(["auth", "token"]);
        #[cfg(windows)]
        gh.creation_flags(0x08000000);
        if let Ok(out) = gh.output() {
            if out.status.success() {
                let tok = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !tok.is_empty() {
                    return Some(tok);
                }
            }
        }

        let mut git = Command::new("git");
        git.args(["credential", "fill"])
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GCM_INTERACTIVE", "never")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        git.creation_flags(0x08000000);

        if let Ok(mut child) = git.spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(b"protocol=https\nhost=github.com\n\n");
            }
            if let Ok(out) = child.wait_with_output() {
                if out.status.success() {
                    let text = String::from_utf8_lossy(&out.stdout);
                    for line in text.lines() {
                        if let Some(pw) = line.strip_prefix("password=") {
                            let tok = pw.trim().to_string();
                            if !tok.is_empty() {
                                return Some(tok);
                            }
                        }
                    }
                }
            }
        }

        None
    }
}

/// Redacts sensitive tokens or keys before logging or displaying.
pub fn redact_secret(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() <= 8 {
        return "****".to_string();
    }
    let prefix: String = trimmed.chars().take(4).collect();
    let suffix: String = trimmed
        .chars()
        .rev()
        .take(4)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    format!("{prefix}****{suffix}")
}

pub fn platform_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(target_os = "linux") {
        "Linux"
    } else {
        "Other"
    }
}

/// Detects whether the OS is currently using Dark mode.
pub fn is_system_dark_mode() -> bool {
    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "AppsUseLightTheme",
            ])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if stdout.contains("0x0") {
                return true;
            }
            if stdout.contains("0x1") {
                return false;
            }
        }
        true
    }
    #[cfg(not(target_os = "windows"))]
    {
        true
    }
}

/// Registers or removes QletManage from OS user login startup.
pub fn set_auto_startup(enabled: bool) -> Result<()> {
    let exe = std::env::current_exe()
        .map_err(|e| QletError::Platform(format!("Cannot resolve current executable: {e}")))?;
    let exe_str = exe.display().to_string();

    #[cfg(target_os = "windows")]
    {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if enabled {
            let status = std::process::Command::new("reg")
                .args(["add", key, "/v", "QletManage", "/t", "REG_SZ", "/d", &format!("\"{exe_str}\""), "/f"])
                .status()
                .map_err(|e| QletError::Platform(format!("Failed to invoke reg.exe: {e}")))?;
            if !status.success() {
                return Err(QletError::Platform("Failed to enable Windows startup entry".into()));
            }
        } else {
            let _ = std::process::Command::new("reg")
                .args(["delete", key, "/v", "QletManage", "/f"])
                .status();
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    {
        let base = directories::BaseDirs::new()
            .ok_or_else(|| QletError::Platform("Missing home directory".into()))?;
        let autostart = base.config_dir().join("autostart").join("qletmanage.desktop");
        if enabled {
            if let Some(parent) = autostart.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let desktop = format!(
                "[Desktop Entry]\nType=Application\nName=QletManage\nExec=\"{exe_str}\"\nX-GNOME-Autostart-enabled=true\n"
            );
            std::fs::write(autostart, desktop)?;
        } else if autostart.exists() {
            let _ = std::fs::remove_file(autostart);
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        let base = directories::BaseDirs::new()
            .ok_or_else(|| QletError::Platform("Missing home directory".into()))?;
        let plist = base
            .home_dir()
            .join("Library/LaunchAgents/dev.qletmanage.QletManage.plist");
        if enabled {
            if let Some(parent) = plist.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let content = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>dev.qletmanage.QletManage</string><key>ProgramArguments</key><array><string>{exe_str}</string></array><key>RunAtLoad</key><true/></dict></plist>\n"
            );
            std::fs::write(plist, content)?;
        } else if plist.exists() {
            let _ = std::fs::remove_file(plist);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_secret_hides_middle() {
        assert_eq!(redact_secret("ghp_1234567890abcdef"), "ghp_****cdef");
        assert_eq!(redact_secret("short"), "****");
    }
}
