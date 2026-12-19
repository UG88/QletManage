use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NavSection {
    Overview,
    UploadCenter,
    Repositories,
    GitChanges,
    BranchesHistory,
    SecurityCenter,
    ProjectAnalyzer,
    Activity,
    Automation,
    Settings,
}

impl NavSection {
    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::UploadCenter => "Upload Center",
            Self::Repositories => "Repositories",
            Self::GitChanges => "Git Changes",
            Self::BranchesHistory => "Branches & History",
            Self::SecurityCenter => "Security Center",
            Self::ProjectAnalyzer => "Project Analyzer",
            Self::Activity => "Activity",
            Self::Automation => "Automation",
            Self::Settings => "Settings",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionState {
    Online,
    Offline,
    Authenticating,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppearanceMode {
    #[default]
    System,
    Dark,
    Light,
}

impl AppearanceMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemePalette {
    #[default]
    Warm,
    HighContrast,
    Slate,
    Forest,
}

impl ThemePalette {
    pub fn label(self) -> &'static str {
        match self {
            Self::Warm => "Warm Amber",
            Self::HighContrast => "High Contrast",
            Self::Slate => "Slate / Nordic",
            Self::Forest => "Forest Pine",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    WarmDark,
    WarmLight,
    HighContrastWarmDark,
    MidnightSlate,
    ForestPine,
    NordicFrost,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::WarmDark => "Warm Dark",
            Self::WarmLight => "Warm Light",
            Self::HighContrastWarmDark => "High-Contrast Dark",
            Self::MidnightSlate => "Midnight Slate",
            Self::ForestPine => "Forest Pine",
            Self::NordicFrost => "Nordic Frost",
        }
    }

    pub fn is_dark(self) -> bool {
        !matches!(self, Self::WarmLight | Self::NordicFrost)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubAccount {
    pub id: String,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub api_base_url: String,
    pub scopes: Vec<String>,
    pub is_active: bool,
    pub added_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepoVisibility {
    Public,
    Private,
    Internal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositorySummary {
    pub id: u64,
    pub name: String,
    pub full_name: String,
    pub owner: String,
    pub description: Option<String>,
    pub visibility: RepoVisibility,
    pub default_branch: String,
    pub html_url: String,
    pub clone_url: String,
    pub ssh_url: String,
    pub language: Option<String>,
    pub stargazers_count: u64,
    pub forks_count: u64,
    pub open_issues_count: u64,
    pub size_kb: u64,
    pub updated_at: DateTime<Utc>,
    pub archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRepoRequest {
    pub owner: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub private: bool,
    pub auto_init: bool,
    pub gitignore_template: Option<String>,
    pub license_template: Option<String>,
    pub default_branch: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BranchInfo {
    pub name: String,
    pub commit_sha: String,
    pub is_head: bool,
    pub is_remote: bool,
    pub ahead: usize,
    pub behind: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitInfo {
    pub sha: String,
    pub short_sha: String,
    pub message: String,
    pub author_name: String,
    pub author_email: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileChangeKind {
    Untracked,
    Modified,
    Added,
    Deleted,
    Renamed,
    Conflicted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitFileStatus {
    pub path: String,
    pub staged: bool,
    pub kind: FileChangeKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScanStatus {
    NotScanned,
    Scanning,
    Clean,
    Suspicious,
    Malicious,
    Unknown,
    ScanFailed,
}

impl ScanStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::NotScanned => "Not scanned",
            Self::Scanning => "Scanning",
            Self::Clean => "Clean",
            Self::Suspicious => "Suspicious",
            Self::Malicious => "Malicious",
            Self::Unknown => "Unknown",
            Self::ScanFailed => "Scan failed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "Info",
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Critical => "Critical",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityFinding {
    pub id: String,
    pub severity: Severity,
    pub category: String,
    pub title: String,
    pub file_path: String,
    pub line_number: Option<usize>,
    pub sha256: Option<String>,
    pub source: String,
    pub redacted_excerpt: Option<String>,
    pub next_action: String,
    pub detected_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirusTotalVerdict {
    pub sha256: String,
    pub status: ScanStatus,
    pub malicious: u32,
    pub suspicious: u32,
    pub harmless: u32,
    pub undetected: u32,
    pub total_engines: u32,
    pub analysis_date: Option<DateTime<Utc>>,
    pub permalink: Option<String>,
    pub engine_highlights: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictPolicy {
    Ask,
    Overwrite,
    Skip,
    KeepBoth,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StagedUploadItem {
    pub relative_path: String,
    pub source_path: PathBuf,
    pub size_bytes: u64,
    pub sha256: String,
    pub blake3: String,
    pub excluded: bool,
    pub exclusion_reason: Option<String>,
    pub is_duplicate_of: Option<String>,
    pub scan_status: ScanStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UploadJobState {
    Queued,
    Preparing,
    Scanning,
    Committing,
    Pushing,
    Verifying,
    Completed,
    Paused,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadJob {
    pub id: String,
    pub title: String,
    pub destination_repo: String,
    pub destination_branch: String,
    pub total_files: usize,
    pub processed_files: usize,
    pub total_bytes: u64,
    pub transferred_bytes: u64,
    pub bytes_per_sec: Option<f64>,
    pub eta_seconds: Option<u64>,
    pub state: UploadJobState,
    pub error_message: Option<String>,
    pub commit_sha: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityRecord {
    pub id: String,
    pub kind: String,
    pub summary: String,
    pub detail: String,
    pub status: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationRule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub trigger: String,
    pub run_secret_scan: bool,
    pub run_vt_hash_lookup: bool,
    pub auto_generate_gitignore: bool,
    pub max_file_size_mb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub first_run_completed: bool,
    pub theme: ThemeMode,
    pub appearance_mode: AppearanceMode,
    pub theme_palette: ThemePalette,
    pub launch_at_startup: bool,
    pub minimize_to_tray: bool,
    pub reduced_motion: bool,
    pub staging_dir: PathBuf,
    pub max_file_size_mb: u64,
    pub virustotal_configured: bool,
    pub allow_vt_file_upload_with_prompt: bool,
    pub default_conflict_policy: ConflictPolicy,
    pub update_channel: String,
    pub update_repo: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            first_run_completed: false,
            theme: ThemeMode::WarmDark,
            appearance_mode: AppearanceMode::System,
            theme_palette: ThemePalette::Warm,
            launch_at_startup: false,
            minimize_to_tray: true,
            reduced_motion: false,
            staging_dir: std::env::temp_dir().join("qletmanage-staging"),
            max_file_size_mb: 95,
            virustotal_configured: false,
            allow_vt_file_upload_with_prompt: true,
            default_conflict_policy: ConflictPolicy::Ask,
            update_channel: "stable".to_string(),
            update_repo: "ug88/QletManage".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationItem {
    pub id: String,
    pub severity: Severity,
    pub title: String,
    pub message: String,
    pub read: bool,
    pub created_at: DateTime<Utc>,
}
