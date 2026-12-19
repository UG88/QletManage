use chrono::Utc;
use qletmanage_core::{Result, SecurityFinding, Severity};
use regex::Regex;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct SecretRule {
    pub id: &'static str,
    pub category: &'static str,
    pub title: &'static str,
    pub severity: Severity,
    pub pattern: Regex,
    pub next_action: &'static str,
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub max_file_size_bytes: u64,
    pub max_text_scan_bytes: u64,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            max_file_size_bytes: 95 * 1024 * 1024,
            max_text_scan_bytes: 2 * 1024 * 1024,
        }
    }
}

pub fn default_rules() -> Vec<SecretRule> {
    vec![
        SecretRule {
            id: "gh-pat",
            category: "Access Token",
            title: "GitHub Personal Access Token",
            severity: Severity::Critical,
            pattern: Regex::new(r"\b(gh[pousr]_[A-Za-z0-9_]{20,}|github_pat_[A-Za-z0-9_]{20,})\b")
                .expect("valid regex"),
            next_action: "Revoke the token in GitHub Settings and remove it from the file.",
        },
        SecretRule {
            id: "aws-key",
            category: "Cloud Credential",
            title: "AWS Access Key ID",
            severity: Severity::Critical,
            pattern: Regex::new(r"\b(AKIA|ASIA)[0-9A-Z]{16}\b").expect("valid regex"),
            next_action: "Rotate the IAM access key and move credentials to environment variables.",
        },
        SecretRule {
            id: "private-key",
            category: "Private Key",
            title: "PEM Private Key Material",
            severity: Severity::Critical,
            pattern: Regex::new(r"-----BEGIN (RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY-----")
                .expect("valid regex"),
            next_action: "Exclude private keys from version control and rotate compromised keys.",
        },
        SecretRule {
            id: "db-url",
            category: "Database Credential",
            title: "Database URL with Embedded Credentials",
            severity: Severity::High,
            pattern: Regex::new(
                r"(postgres|postgresql|mysql|mongodb(\+srv)?|redis)://[^:\s/@]+:[^@\s]+@[^\s]+",
            )
            .expect("valid regex"),
            next_action: "Remove embedded password from connection string and use secret injection.",
        },
        SecretRule {
            id: "api-key-assign",
            category: "API Key / Password",
            title: "Hardcoded Secret Assignment",
            severity: Severity::High,
            pattern: Regex::new(
                r#"(?i)\b(api_key|apikey|secret_key|access_token|auth_token|db_password|password)\s*[:=]\s*['"][A-Za-z0-9_\-\./+=]{12,}['"]"#,
            )
            .expect("valid regex"),
            next_action: "Replace hardcoded secret with an environment variable or secret manager.",
        },
        SecretRule {
            id: "sk-token",
            category: "API Key",
            title: "Provider Secret Key (sk-...)",
            severity: Severity::High,
            pattern: Regex::new(r"\bsk-[A-Za-z0-9_\-]{20,}\b").expect("valid regex"),
            next_action: "Revoke the API key and exclude .env or config files from upload.",
        },
        SecretRule {
            id: "google-api-key",
            category: "API Key",
            title: "Google API Key (AIza...)",
            severity: Severity::High,
            pattern: Regex::new(r"\bAIza[0-9A-Za-z_\-]{35}\b").expect("valid regex"),
            next_action: "Restrict or revoke the Google API key and move it out of source files.",
        },
        SecretRule {
            id: "slack-token",
            category: "Access Token",
            title: "Slack Token (xox...)",
            severity: Severity::Critical,
            pattern: Regex::new(r"\bxox[baprs]-[A-Za-z0-9\-]{10,}\b").expect("valid regex"),
            next_action: "Revoke the Slack token and rotate workspace credentials.",
        },
    ]
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn scan_directory(root: &Path, options: &ScanOptions) -> Result<Vec<SecurityFinding>> {
    let rules = default_rules();
    let mut findings = Vec::new();
    let mut counter = 0usize;

    for entry in WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            name != ".git"
        })
    {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        if !entry.file_type().is_file() {
            continue;
        }

        let path = entry.path();
        let rel = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");

        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };

        let file_hash = sha256_file(path).ok();

        if meta.len() > options.max_file_size_bytes {
            counter += 1;
            findings.push(SecurityFinding {
                id: format!("sec-{counter}"),
                severity: Severity::Medium,
                category: "Oversized File".to_string(),
                title: format!(
                    "File exceeds {} MiB limit",
                    options.max_file_size_bytes / (1024 * 1024)
                ),
                file_path: rel.clone(),
                line_number: None,
                sha256: file_hash.clone(),
                source: "Local Preflight".to_string(),
                redacted_excerpt: None,
                next_action: "Exclude large binary or use Git LFS before pushing to GitHub."
                    .to_string(),
                detected_at: Utc::now(),
            });
        }

        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            let lower = ext.to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "exe" | "dll" | "bat" | "cmd" | "ps1" | "msi" | "scr"
            ) {
                counter += 1;
                findings.push(SecurityFinding {
                    id: format!("sec-{counter}"),
                    severity: Severity::Low,
                    category: "Executable / Script".to_string(),
                    title: format!("Binary or script file (.{lower})"),
                    file_path: rel.clone(),
                    line_number: None,
                    sha256: file_hash.clone(),
                    source: "Local Preflight".to_string(),
                    redacted_excerpt: None,
                    next_action:
                        "Verify this executable is intentional or run a VirusTotal hash check."
                            .to_string(),
                    detected_at: Utc::now(),
                });
            }
        }

        if meta.len() <= options.max_text_scan_bytes {
            if let Ok(bytes) = std::fs::read(path) {
                // Skip binary files containing null bytes
                if bytes.iter().take(4096).any(|&b| b == 0) {
                    continue;
                }
                let text = String::from_utf8_lossy(&bytes);
                for (idx, line) in text.lines().enumerate() {
                    for rule in &rules {
                        if rule.pattern.is_match(line) {
                            counter += 1;
                            findings.push(SecurityFinding {
                                id: format!("sec-{counter}"),
                                severity: rule.severity,
                                category: rule.category.to_string(),
                                title: rule.title.to_string(),
                                file_path: rel.clone(),
                                line_number: Some(idx + 1),
                                sha256: file_hash.clone(),
                                source: "Local Secret Scanner".to_string(),
                                redacted_excerpt: Some(redact_line_all(line, &rules)),
                                next_action: rule.next_action.to_string(),
                                detected_at: Utc::now(),
                            });
                        }
                    }
                }
            }
        }
    }

    findings.sort_by(|a, b| b.severity.cmp(&a.severity));
    Ok(findings)
}

fn redact_line_all(line: &str, rules: &[SecretRule]) -> String {
    let mut sanitized = line.to_string();
    for rule in rules {
        sanitized = rule
            .pattern
            .replace_all(&sanitized, |caps: &regex::Captures| {
                let m = caps.get(0).map(|m| m.as_str()).unwrap_or("");
                let prefix: String = m.chars().take(4).collect();
                format!("{prefix}****[REDACTED]")
            })
            .into_owned();
    }
    sanitized.trim().chars().take(160).collect()
}

pub fn export_findings_markdown(findings: &[SecurityFinding]) -> String {
    let mut md = String::from("# QletManage Security Scan Report\n\n");
    if findings.is_empty() {
        md.push_str("No security findings detected.\n");
        return md;
    }
    md.push_str("| Severity | Category | Title | File | Line | SHA-256 | Action |\n");
    md.push_str("| :--- | :--- | :--- | :--- | :--- | :--- | :--- |\n");
    for f in findings {
        let line = f
            .line_number
            .map(|n| n.to_string())
            .unwrap_or_else(|| "-".to_string());
        let sha = f
            .sha256
            .as_deref()
            .map(|s| &s[..12.min(s.len())])
            .unwrap_or("-");
        md.push_str(&format!(
            "| {} | {} | {} | `{}` | {} | `{}` | {} |\n",
            f.severity.label(),
            f.category,
            f.title,
            f.file_path,
            line,
            sha,
            f.next_action
        ));
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn detects_and_redacts_secrets() {
        let dir = TempDir::new().expect("tempdir");
        let env_file = dir.path().join(".env");
        std::fs::write(
            &env_file,
            "GITHUB_TOKEN=ghp_1234567890abcdefghij123456\nDB_URL=postgres://admin:supersecret@localhost:5432/app\n",
        )
        .expect("write .env");

        let findings = scan_directory(dir.path(), &ScanOptions::default()).expect("scan");
        assert!(findings.len() >= 2);
        for f in &findings {
            if let Some(excerpt) = &f.redacted_excerpt {
                assert!(!excerpt.contains("1234567890abcdefghij"));
                assert!(!excerpt.contains("supersecret"));
                assert!(excerpt.contains("[REDACTED]"));
            }
        }
    }

    #[test]
    fn redacts_multiple_secrets_on_same_line_and_flags_binaries() {
        let dir = TempDir::new().expect("tempdir");
        std::fs::write(
            dir.path().join("multi.env"),
            "AWS=AKIA1234567890ABCDEF SLACK=xoxb-1234567890-abcdef GKEY=AIzaSyDummyKey1234567890123456789012345\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("tool.ps1"), "Write-Host 'hi'\n").unwrap();
        std::fs::write(
            dir.path().join("blob.bin"),
            b"\x00\x01\x02ghp_1234567890abcdefghij123456",
        )
        .unwrap();

        let opts = ScanOptions {
            max_file_size_bytes: 512,
            ..Default::default()
        };
        let findings = scan_directory(dir.path(), &opts).expect("scan");
        assert!(findings.iter().any(|f| f.title.contains("AWS")));
        assert!(findings.iter().any(|f| f.title.contains("Slack")));
        assert!(findings.iter().any(|f| f.title.contains("Google")));
        assert!(findings.iter().any(|f| f.category == "Executable / Script"));

        for f in &findings {
            if let Some(excerpt) = &f.redacted_excerpt {
                assert!(!excerpt.contains("AKIA1234567890ABCDEF"));
                assert!(!excerpt.contains("xoxb-1234567890-abcdef"));
                assert!(!excerpt.contains("AIzaSyDummyKey1234567890123456789012345"));
            }
        }

        let md = export_findings_markdown(&findings);
        assert!(!md.contains("AKIA1234567890ABCDEF"));
        assert!(!md.contains("xoxb-1234567890-abcdef"));
    }
}
