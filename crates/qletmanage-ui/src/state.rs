use qletmanage_core::{
    ActivityRecord, AppSettings, AppearanceMode, AutomationRule, BranchInfo, CommitInfo,
    ConflictPolicy, ConnectionState, CreateRepoRequest, GitFileStatus, GitHubAccount, NavSection,
    NotificationItem, RepoVisibility, RepositorySummary, SecurityFinding, StagedUploadItem,
    ThemeMode, ThemePalette, UploadJob, VirusTotalVerdict,
};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepoSortMode {
    Updated,
    Stars,
    Name,
}

#[derive(Debug, Clone)]
pub struct RepoWorkflowRunInfo {
    pub name: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub html_url: String,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct RepoReleaseInfo {
    pub tag_name: String,
    pub name: Option<String>,
    pub html_url: String,
    pub published_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct QueuedUpload {
    pub repo_full_name: String,
    pub branch: String,
    pub commit_message: String,
    pub conflict_policy: ConflictPolicy,
    pub create_new_repo: Option<CreateRepoRequest>,
}

#[derive(Debug, Clone)]
pub enum ConfirmAction {
    PushGitRemote,
    RemoveGitHubAccount {
        account_id: String,
        username: String,
    },
    ClearStagedUpload,
    DeleteRepoFile {
        owner: String,
        repo: String,
        path: String,
        branch: String,
        message: String,
        sha: String,
    },
}

#[derive(Debug, Clone)]
pub struct RepoFileEntryInfo {
    pub name: String,
    pub path: String,
    pub sha: String,
    pub size: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Default)]
pub struct GitHubProfileDraft {
    pub login: String,
    pub name: String,
    pub bio: String,
    pub company: String,
    pub location: String,
    pub blog: String,
    pub public_repos: u64,
    pub private_repos: u64,
    pub followers: u64,
    pub following: u64,
    pub html_url: String,
}

#[derive(Debug, Clone)]
pub struct ToastMessage {
    pub id: u64,
    pub title: String,
    pub message: String,
    pub is_error: bool,
    pub created_at: std::time::Instant,
}

#[derive(Debug, Clone)]
pub struct AnalyzerDraftState {
    pub target_dir: String,
    pub project_name: String,
    pub ecosystems: Vec<String>,
    pub manifests: Vec<String>,
    pub generated_folders: Vec<String>,
    pub has_git: bool,
    pub has_readme: bool,
    pub has_license: bool,
    pub has_gitignore: bool,
    pub total_files: usize,
    pub total_bytes: u64,
    pub gitignore_draft: String,
    pub readme_draft: String,
}

impl Default for AnalyzerDraftState {
    fn default() -> Self {
        Self {
            target_dir: String::new(),
            project_name: String::new(),
            ecosystems: Vec::new(),
            manifests: Vec::new(),
            generated_folders: Vec::new(),
            has_git: false,
            has_readme: false,
            has_license: false,
            has_gitignore: false,
            total_files: 0,
            total_bytes: 0,
            gitignore_draft: String::new(),
            readme_draft: String::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum UiAction {
    Navigate(NavSection),
    ConnectGitHubToken {
        token: String,
    },
    ImportGitHubTokenFromCli,
    SwitchGitHubAccount {
        account_id: String,
    },
    RemoveGitHubAccount {
        account_id: String,
    },
    RefreshRepositories,
    SelectRepository(RepositorySummary),
    UpdateRepository {
        owner: String,
        repo: String,
        description: Option<String>,
        private: Option<bool>,
    },
    SearchGitHubRepositories {
        query: String,
    },
    LoadRepoContents {
        owner: String,
        repo: String,
        path: String,
        branch: String,
    },
    OpenRepoFile {
        owner: String,
        repo: String,
        path: String,
        branch: String,
    },
    SaveRepoFile {
        owner: String,
        repo: String,
        path: String,
        branch: String,
        message: String,
        content: String,
        sha: Option<String>,
    },
    DeleteRepoFile {
        owner: String,
        repo: String,
        path: String,
        branch: String,
        message: String,
        sha: String,
    },
    RefreshGitHubProfile,
    UpdateGitHubProfile {
        name: String,
        bio: String,
        company: String,
        location: String,
        blog: String,
    },
    ClearUploadQueue,
    CreateRepository(CreateRepoRequest),
    CloneRepository {
        repo: RepositorySummary,
    },
    DeleteRepository {
        owner: String,
        repo: String,
    },
    PickUploadFolder,
    PickUploadZip,
    PickUploadFiles,
    StageDroppedPaths(Vec<PathBuf>),
    ClearStagedUpload,
    RunUploadSecurityPreflight,
    StartUploadAndPush {
        repo_full_name: String,
        branch: String,
        commit_message: String,
        conflict_policy: ConflictPolicy,
        create_new_repo: Option<CreateRepoRequest>,
    },
    PickGitRepoFolder,
    RefreshGitStatus,
    StageGitFile {
        path: String,
    },
    UnstageGitFile {
        path: String,
    },
    StageAllGitFiles,
    CommitGitChanges {
        message: String,
    },
    FetchGitRemote,
    PullGitRemote,
    PushGitRemote,
    CreateGitBranch {
        name: String,
    },
    CheckoutGitBranch {
        name: String,
    },
    VerifyRemoteCommit {
        sha: String,
    },
    RunLocalSecurityScan {
        path: PathBuf,
    },
    RunVirusTotalHashLookup {
        sha256: String,
        file_path: String,
    },
    SubmitFileToVirusTotalWithConsent {
        path: PathBuf,
        has_secrets: bool,
    },
    ExportSecurityReport,
    PickAnalyzerFolder,
    RunProjectAnalysis {
        path: PathBuf,
    },
    SaveAnalyzerFile {
        path: PathBuf,
        content: String,
    },
    SaveVirusTotalKey {
        api_key: String,
    },
    DeleteVirusTotalKey,
    SaveSettings(AppSettings),
    SetAutoStartup(bool),
    HideToTray,
    UninstallApp { remove_all_data: bool },
    PickStagingFolder,
    ToggleTheme,
    OpenInExplorer(PathBuf),
    OpenUrl(String),
    ToggleGitDiffStaged(bool),
    SuggestCommitMessage {
        for_upload: bool,
    },
    SaveAutomationRule(AutomationRule),
    CheckForUpdates,
    CompleteOnboarding {
        skip: bool,
    },
    MarkAllNotificationsRead,
}

pub struct UiState {
    pub active_nav: NavSection,
    pub overview_chart_tab: usize,
    pub global_search: String,
    pub connection_state: ConnectionState,
    pub settings: AppSettings,
    pub accounts: Vec<GitHubAccount>,
    pub repositories: Vec<RepositorySummary>,
    pub repos_loading: bool,
    pub repos_error: Option<String>,
    pub repo_sort_by_stars: bool,
    pub repo_sort_mode: RepoSortMode,
    pub repo_filter_visibility: Option<RepoVisibility>,
    pub repo_orgs: Vec<String>,
    pub selected_repo: Option<RepositorySummary>,
    pub repo_details_loading: bool,
    pub repo_branches: Vec<BranchInfo>,
    pub repo_workflow_runs: Vec<RepoWorkflowRunInfo>,
    pub repo_releases: Vec<RepoReleaseInfo>,
    pub repo_edit_description: String,
    pub repos_tab: usize,
    pub github_explore_query: String,
    pub github_explore_results: Vec<RepositorySummary>,
    pub github_explore_loading: bool,
    pub github_explore_error: Option<String>,

    // GitHub File Editor & Profile
    pub editor_branch: String,
    pub editor_dir_path: String,
    pub editor_entries: Vec<RepoFileEntryInfo>,
    pub editor_loading: bool,
    pub editor_file_path: Option<String>,
    pub editor_file_sha: Option<String>,
    pub editor_file_content: String,
    pub editor_new_file_path: String,
    pub editor_commit_message: String,
    pub editor_saving: bool,
    pub gh_profile: GitHubProfileDraft,
    pub gh_profile_loading: bool,
    pub gh_profile_saving: bool,

    // Create repo modal
    pub show_create_repo_modal: bool,
    pub new_repo_name: String,
    pub new_repo_desc: String,
    pub new_repo_private: bool,
    pub new_repo_auto_init: bool,
    pub new_repo_gitignore: String,
    pub new_repo_license: String,

    // Delete repo confirmation
    pub pending_delete_repo: Option<RepositorySummary>,
    pub delete_confirm_text: String,
    pub pending_confirm: Option<ConfirmAction>,

    // Upload Center
    pub staged_items: Vec<StagedUploadItem>,
    pub staging_root: Option<PathBuf>,
    pub show_excluded_items: bool,
    pub upload_repo_idx: usize,
    pub upload_branch: String,
    pub upload_commit_msg: String,
    pub upload_create_new_repo: bool,
    pub upload_new_repo_name: String,
    pub upload_new_repo_private: bool,
    pub active_upload_job: Option<UploadJob>,
    pub upload_queue: Vec<QueuedUpload>,
    pub staging_busy: bool,
    pub upload_busy: bool,

    // Git Changes & Branches
    pub active_git_repo_path: Option<PathBuf>,
    pub git_statuses: Vec<GitFileStatus>,
    pub git_diff_text: String,
    pub git_diff_staged: bool,
    pub git_commit_message: String,
    pub git_branches: Vec<BranchInfo>,
    pub git_commits: Vec<CommitInfo>,
    pub new_branch_name: String,
    pub verified_remote_commit: Option<String>,
    pub git_busy: bool,

    // Security Center
    pub security_findings: Vec<SecurityFinding>,
    pub vt_verdicts: Vec<VirusTotalVerdict>,
    pub security_scan_target: String,
    pub security_busy: bool,
    pub pending_vt_upload: Option<(PathBuf, bool)>,
    pub vt_consent_checked: bool,

    // Project Analyzer
    pub analyzer: AnalyzerDraftState,
    pub pending_overwrite_file: Option<(PathBuf, String)>,

    // Activity, Automation, Notifications
    pub activities: Vec<ActivityRecord>,
    pub automation_rules: Vec<AutomationRule>,
    pub notifications: Vec<NotificationItem>,
    pub show_notifications_popover: bool,

    // Settings & Onboarding inputs
    pub github_token_input: String,
    pub vt_key_input: String,
    pub staging_dir_input: String,
    pub update_status_text: Option<String>,
    pub update_release_url: Option<String>,
    pub show_onboarding_modal: bool,
    pub show_uninstall_modal: bool,
    pub uninstall_remove_all_data: bool,
    pub uninstall_confirm_text: String,
    pub toasts: Vec<ToastMessage>,
    pub logo_texture: Option<egui::TextureHandle>,
    pub system_is_dark: bool,
}

impl UiState {
    pub fn new(settings: AppSettings) -> Self {
        let staging_dir_input = settings.staging_dir.display().to_string();
        let show_onboarding_modal = !settings.first_run_completed;
        Self {
            active_nav: NavSection::Overview,
            overview_chart_tab: 0,
            global_search: String::new(),
            connection_state: ConnectionState::Offline,
            settings,
            accounts: Vec::new(),
            repositories: Vec::new(),
            repos_loading: false,
            repos_error: None,
            repo_sort_by_stars: false,
            repo_sort_mode: RepoSortMode::Updated,
            repo_filter_visibility: None,
            repo_orgs: Vec::new(),
            selected_repo: None,
            repo_details_loading: false,
            repo_branches: Vec::new(),
            repo_workflow_runs: Vec::new(),
            repo_releases: Vec::new(),
            repo_edit_description: String::new(),
            repos_tab: 0,
            github_explore_query: String::new(),
            github_explore_results: Vec::new(),
            github_explore_loading: false,
            github_explore_error: None,
            editor_branch: "main".to_string(),
            editor_dir_path: String::new(),
            editor_entries: Vec::new(),
            editor_loading: false,
            editor_file_path: None,
            editor_file_sha: None,
            editor_file_content: String::new(),
            editor_new_file_path: String::new(),
            editor_commit_message: String::new(),
            editor_saving: false,
            gh_profile: GitHubProfileDraft::default(),
            gh_profile_loading: false,
            gh_profile_saving: false,
            show_create_repo_modal: false,
            new_repo_name: String::new(),
            new_repo_desc: String::new(),
            new_repo_private: true,
            new_repo_auto_init: false,
            new_repo_gitignore: String::new(),
            new_repo_license: String::new(),
            pending_delete_repo: None,
            delete_confirm_text: String::new(),
            pending_confirm: None,
            staged_items: Vec::new(),
            staging_root: None,
            show_excluded_items: true,
            upload_repo_idx: 0,
            upload_branch: "main".to_string(),
            upload_commit_msg: "Upload project via QletManage".to_string(),
            upload_create_new_repo: false,
            upload_new_repo_name: String::new(),
            upload_new_repo_private: true,
            active_upload_job: None,
            upload_queue: Vec::new(),
            staging_busy: false,
            upload_busy: false,
            active_git_repo_path: None,
            git_statuses: Vec::new(),
            git_diff_text: String::new(),
            git_diff_staged: false,
            git_commit_message: String::new(),
            git_branches: Vec::new(),
            git_commits: Vec::new(),
            new_branch_name: String::new(),
            verified_remote_commit: None,
            git_busy: false,
            security_findings: Vec::new(),
            vt_verdicts: Vec::new(),
            security_scan_target: String::new(),
            security_busy: false,
            pending_vt_upload: None,
            vt_consent_checked: false,
            analyzer: AnalyzerDraftState::default(),
            pending_overwrite_file: None,
            activities: Vec::new(),
            automation_rules: Vec::new(),
            notifications: Vec::new(),
            show_notifications_popover: false,
            github_token_input: String::new(),
            vt_key_input: String::new(),
            staging_dir_input,
            update_status_text: None,
            update_release_url: None,
            show_onboarding_modal,
            show_uninstall_modal: false,
            uninstall_remove_all_data: false,
            uninstall_confirm_text: String::new(),
            toasts: Vec::new(),
            logo_texture: None,
            system_is_dark: true,
        }
    }

    pub fn active_account(&self) -> Option<&GitHubAccount> {
        self.accounts.iter().find(|a| a.is_active)
    }

    pub fn active_theme(&self) -> ThemeMode {
        let is_dark = match self.settings.appearance_mode {
            AppearanceMode::System => self.system_is_dark,
            AppearanceMode::Dark => true,
            AppearanceMode::Light => false,
        };
        match (self.settings.theme_palette, is_dark) {
            (ThemePalette::Warm, true) => ThemeMode::WarmDark,
            (ThemePalette::Warm, false) => ThemeMode::WarmLight,
            (ThemePalette::HighContrast, true) => ThemeMode::HighContrastWarmDark,
            (ThemePalette::HighContrast, false) => ThemeMode::WarmLight,
            (ThemePalette::Slate, true) => ThemeMode::MidnightSlate,
            (ThemePalette::Slate, false) => ThemeMode::NordicFrost,
            (ThemePalette::Forest, true) => ThemeMode::ForestPine,
            (ThemePalette::Forest, false) => ThemeMode::NordicFrost,
        }
    }
}
