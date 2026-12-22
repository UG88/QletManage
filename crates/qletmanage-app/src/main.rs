#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use chrono::Utc;
use eframe::egui;
use qletmanage_core::{
    ActivityRecord, AppearanceMode, AutomationRule, BranchInfo, CommitInfo, ConnectionState,
    GitFileStatus, GitHubAccount, NavSection, NotificationItem, RepositorySummary, SecurityFinding,
    Severity, UploadJob, UploadJobState, VirusTotalVerdict,
};
use qletmanage_database::Database;
use qletmanage_github::GitHubClient;
use qletmanage_platform::{
    is_system_dark_mode, redact_secret, set_auto_startup, AppPaths, CredentialStore,
};
use qletmanage_project_analyzer::analyze_project;
use qletmanage_security::{export_findings_markdown, scan_directory, ScanOptions};
use qletmanage_ui::{
    render_app, AnalyzerDraftState, GitHubProfileDraft, QueuedUpload, RepoFileEntryInfo,
    RepoReleaseInfo, RepoWorkflowRunInfo, ToastMessage, UiAction, UiState,
};
use qletmanage_upload::{copy_staged_to_repo, stage_inputs, ExclusionConfig, StagingSummary};
use qletmanage_virustotal::VirusTotalClient;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{error, info};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{
    Icon as TrayIconImage, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

enum AppEvent {
    Toast {
        title: String,
        message: String,
        is_error: bool,
    },
    AccountConnected {
        account: GitHubAccount,
        token: String,
    },
    AccountConnectFailed(String),
    RepositoriesLoaded {
        repos: Vec<RepositorySummary>,
        orgs: Vec<String>,
    },
    RepositoriesFailed(String),
    RepoDetailsLoaded {
        full_name: String,
        branches: Vec<BranchInfo>,
        runs: Vec<RepoWorkflowRunInfo>,
        releases: Vec<RepoReleaseInfo>,
    },
    RepositoryUpdated(RepositorySummary),
    GitHubSearchLoaded(Vec<RepositorySummary>),
    GitHubSearchFailed(String),
    RepoContentsLoaded {
        path: String,
        entries: Vec<RepoFileEntryInfo>,
    },
    RepoFileLoaded {
        path: String,
        sha: String,
        content: String,
    },
    RepoFileSaved {
        path: String,
        commit_sha: String,
    },
    RepoFileDeleted {
        path: String,
    },
    GitHubProfileLoaded(GitHubProfileDraft),
    GitHubProfileFailed(String),
    RepositoryCreated(RepositorySummary),
    RepositoryDeleted(String),
    StagingReady(StagingSummary),
    UploadJobUpdated(UploadJob),
    GitRefreshed {
        repo_path: PathBuf,
        statuses: Vec<GitFileStatus>,
        diff_text: String,
        branches: Vec<BranchInfo>,
        commits: Vec<CommitInfo>,
    },
    RemoteCommitVerified(String),
    SecurityScanFinished(Vec<SecurityFinding>),
    SecurityScanFailed(String),
    VirusTotalResult(VirusTotalVerdict),
    ProjectAnalyzed(AnalyzerDraftState),
    UpdateCheckResult {
        message: String,
        release_url: Option<String>,
    },
    ActivityLogged(ActivityRecord),
}

static QUITTING: AtomicBool = AtomicBool::new(false);
static IS_HIDDEN: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "windows")]
fn win32_set_window_visible(visible: bool) {
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> isize;
        fn ShowWindow(h_wnd: isize, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(h_wnd: isize) -> i32;
    }
    let title: Vec<u16> = "QletManage\0".encode_utf16().collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if hwnd != 0 {
            if visible {
                ShowWindow(hwnd, 9); // SW_RESTORE
                SetForegroundWindow(hwnd);
            } else {
                ShowWindow(hwnd, 0); // SW_HIDE
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn win32_set_window_visible(_visible: bool) {}

enum TrayAction {
    Show,
    Hide,
    OpenNav(NavSection),
    SyncRepos,
    CheckUpdates,
    Quit,
}

struct TrayState {
    _tray: TrayIcon,
    toggle_item: MenuItem,
    rx: Receiver<TrayAction>,
}

struct QletManageApp {
    state: UiState,
    db: Database,
    paths: AppPaths,
    runtime: tokio::runtime::Runtime,
    tx: Sender<AppEvent>,
    rx: Receiver<AppEvent>,
    last_staging: Option<StagingSummary>,
    toast_seq: u64,
    tray: Option<TrayState>,
    quitting: bool,
    cached_github_token: Option<String>,
    last_git_poll: std::time::Instant,
    last_repo_poll: std::time::Instant,
}

fn is_safe_external_url(url: &str) -> bool {
    let u = url.trim();
    if !u.starts_with("https://") || u.len() > 2048 {
        return false;
    }
    if u.chars().any(|c| {
        c.is_control()
            || c.is_whitespace()
            || matches!(
                c,
                '"' | '\'' | '`' | ';' | '&' | '|' | '<' | '>' | '$' | '(' | ')' | '{' | '}' | '\\'
            )
    }) {
        return false;
    }
    let lower = u.to_ascii_lowercase();
    !["%0", "%22", "%27", "%3b", "%7c", "%26", "%60"]
        .iter()
        .any(|pat| lower.contains(pat))
}

fn discover_local_git_repo() -> Option<PathBuf> {
    let mut cur = std::env::current_dir().ok()?;
    loop {
        if cur.join(".git").exists() {
            return Some(cur);
        }
        if !cur.pop() {
            break;
        }
    }
    None
}

impl QletManageApp {
    fn new() -> anyhow::Result<Self> {
        let paths = AppPaths::discover()?;
        let db = Database::open(&paths.db_path)?;
        let mut settings = db.load_settings()?;
        if settings.staging_dir.as_os_str().is_empty() {
            settings.staging_dir = paths.default_staging_dir.clone();
        }

        let mut state = UiState::new(settings);
        state.system_is_dark = is_system_dark_mode();
        state.accounts = db.list_accounts()?;
        state.activities = db.list_activity(100)?;
        state.security_findings = db.list_findings(200)?;

        let mut rules = db.list_automation_rules()?;
        if rules.is_empty() {
            let default_rule = AutomationRule {
                id: "default-preflight".to_string(),
                name: "Pre-Upload Safety Check".to_string(),
                enabled: true,
                trigger: "On Stage / Drop".to_string(),
                run_secret_scan: true,
                run_vt_hash_lookup: false,
                auto_generate_gitignore: true,
                max_file_size_mb: 95,
            };
            let _ = db.save_automation_rule(&default_rule);
            rules.push(default_rule);
        }
        state.automation_rules = rules;

        if state.active_account().is_some() {
            state.connection_state = ConnectionState::Online;
        }
        if state.active_git_repo_path.is_none() {
            state.active_git_repo_path = discover_local_git_repo();
        }

        let runtime = tokio::runtime::Runtime::new()?;
        let (tx, rx) = mpsc::channel();
        let now = std::time::Instant::now();

        let mut app = Self {
            state,
            db,
            paths,
            runtime,
            tx,
            rx,
            last_staging: None,
            toast_seq: 0,
            tray: None,
            quitting: false,
            cached_github_token: None,
            last_git_poll: now,
            last_repo_poll: now,
        };

        app.cached_github_token = app
            .state
            .active_account()
            .and_then(|acc| CredentialStore::get_github_token(&acc.id).ok().flatten());

        if let Some(repo) = app.state.active_git_repo_path.clone() {
            app.refresh_git_repo(&repo);
        }
        if app.state.active_account().is_some() {
            app.dispatch_refresh_repos();
        }

        if app.state.active_account().is_some() {
            app.dispatch_refresh_repos();
        }

        Ok(app)
    }

    fn next_id(prefix: &str) -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        format!("{prefix}-{nanos}")
    }

    fn push_toast(&mut self, title: impl Into<String>, message: impl Into<String>, is_error: bool) {
        let title = title.into();
        let message = message.into();
        let now = std::time::Instant::now();
        if let Some(existing) = self
            .state
            .toasts
            .iter_mut()
            .find(|t| t.title == title && t.message == message)
        {
            existing.created_at = now;
            existing.is_error = is_error;
            return;
        }
        self.toast_seq += 1;
        self.state.toasts.push(ToastMessage {
            id: self.toast_seq,
            title,
            message,
            is_error,
            created_at: now,
        });
        if self.state.toasts.len() > 3 {
            self.state.toasts.remove(0);
        }
    }

    fn log_activity(&self, kind: &str, summary: &str, detail: &str, status: &str) {
        let rec = ActivityRecord {
            id: Self::next_id("act"),
            kind: kind.to_string(),
            summary: summary.to_string(),
            detail: detail.to_string(),
            status: status.to_string(),
            timestamp: Utc::now(),
        };
        let _ = self.db.insert_activity(&rec);
        let _ = self.tx.send(AppEvent::ActivityLogged(rec));
    }

    fn active_github_token(&self) -> Option<String> {
        if let Some(tok) = &self.cached_github_token {
            return Some(tok.clone());
        }
        let acc = self.state.active_account()?;
        CredentialStore::get_github_token(&acc.id).ok().flatten()
    }

    fn dispatch_refresh_repos(&mut self) {
        let Some(acc) = self.state.active_account().cloned() else {
            self.state.repos_loading = false;
            self.state.repos_error = None;
            return;
        };

        let token = if let Some(tok) = &self.cached_github_token {
            tok.clone()
        } else {
            match CredentialStore::get_github_token(&acc.id) {
                Ok(Some(tok)) => {
                    self.cached_github_token = Some(tok.clone());
                    tok
                }
                Ok(None) => {
                    if let Some(imported) = CredentialStore::import_github_token_from_cli() {
                        let _ = CredentialStore::set_github_token(&acc.id, &imported);
                        self.cached_github_token = Some(imported.clone());
                        imported
                    } else {
                        let msg = format!(
                            "No GitHub token found in OS keychain for @{}. Please reconnect your token in Settings.",
                            acc.username
                        );
                        self.state.repos_loading = false;
                        self.state.repos_error = Some(msg.clone());
                        self.push_toast("GitHub Token Missing", msg, true);
                        return;
                    }
                }
                Err(e) => {
                    let msg = format!(
                        "Failed to read GitHub token for @{} from OS keychain: {e}. Please reconnect your token in Settings.",
                        acc.username
                    );
                    self.state.repos_loading = false;
                    self.state.repos_error = Some(msg.clone());
                    self.push_toast("Keychain Error", msg, true);
                    return;
                }
            }
        };

        self.state.repos_loading = true;
        self.state.repos_error = None;
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            match GitHubClient::new(token) {
                Ok(client) => {
                    let (repos_res, orgs_res, profile_res) = tokio::join!(
                        client.list_repositories(100),
                        client.list_orgs(),
                        client.get_user_profile()
                    );
                    if let Ok(p) = profile_res {
                        let _ = tx.send(AppEvent::GitHubProfileLoaded(GitHubProfileDraft {
                            login: p.login,
                            name: p.name.unwrap_or_default(),
                            bio: p.bio.unwrap_or_default(),
                            company: p.company.unwrap_or_default(),
                            location: p.location.unwrap_or_default(),
                            blog: p.blog.unwrap_or_default(),
                            public_repos: p.public_repos,
                            private_repos: p.owned_private_repos.unwrap_or(0),
                            followers: p.followers,
                            following: p.following,
                            html_url: p.html_url,
                        }));
                    }
                    match repos_res {
                        Ok(repos) => {
                            let orgs = orgs_res
                                .unwrap_or_default()
                                .into_iter()
                                .map(|o| o.login)
                                .collect();
                            let _ = tx.send(AppEvent::RepositoriesLoaded { repos, orgs });
                        }
                        Err(e) => {
                            let _ = tx.send(AppEvent::RepositoriesFailed(e.to_string()));
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::RepositoriesFailed(e.to_string()));
                }
            }
        });
    }

    fn handle_action(&mut self, action: UiAction, ctx: &egui::Context) {
        match action {
            UiAction::Navigate(section) => match section {
                NavSection::GitChanges | NavSection::BranchesHistory => {
                    if let Some(repo) = self.state.active_git_repo_path.clone() {
                        self.refresh_git_repo(&repo);
                    }
                }
                NavSection::Repositories => {
                    if self.state.repositories.is_empty()
                        && self.state.active_account().is_some()
                        && !self.state.repos_loading
                    {
                        self.dispatch_refresh_repos();
                    }
                }
                _ => {}
            },
            UiAction::ConnectGitHubToken { token } => {
                info!("Connecting GitHub account ({})", redact_secret(&token));
                self.state.connection_state = ConnectionState::Authenticating;
                let tx = self.tx.clone();
                let db = self.db.clone();
                self.runtime.spawn(async move {
                    match GitHubClient::new(token.clone()) {
                        Ok(client) => match client.verify_account().await {
                            Ok(acc) => {
                                if let Err(e) = CredentialStore::set_github_token(&acc.id, &token) {
                                    let _ = tx.send(AppEvent::Toast {
                                        title: "Keychain Error".into(),
                                        message: e.to_string(),
                                        is_error: true,
                                    });
                                    return;
                                }
                                let _ = db.upsert_account(&acc);
                                let _ = tx.send(AppEvent::AccountConnected {
                                    account: acc,
                                    token,
                                });
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::AccountConnectFailed(e.to_string()));
                            }
                        },
                        Err(e) => {
                            let _ = tx.send(AppEvent::AccountConnectFailed(e.to_string()));
                        }
                    }
                });
            }
            UiAction::SwitchGitHubAccount { account_id } => {
                if let Err(e) = self.db.set_active_account(&account_id) {
                    self.push_toast("Account Switch Failed", e.to_string(), true);
                } else if let Ok(accs) = self.db.list_accounts() {
                    self.state.accounts = accs;
                    self.cached_github_token = CredentialStore::get_github_token(&account_id)
                        .ok()
                        .flatten();
                    self.state.connection_state = ConnectionState::Online;
                    self.dispatch_refresh_repos();
                }
            }
            UiAction::RemoveGitHubAccount { account_id } => {
                let _ = CredentialStore::delete_github_token(&account_id);
                let _ = self.db.delete_account(&account_id);
                self.state.accounts = self.db.list_accounts().unwrap_or_default();
                self.cached_github_token = self
                    .state
                    .active_account()
                    .and_then(|acc| CredentialStore::get_github_token(&acc.id).ok().flatten());
                if self.state.active_account().is_none() {
                    self.state.connection_state = ConnectionState::Offline;
                    self.state.repositories.clear();
                }
            }
            UiAction::ImportGitHubTokenFromCli => {
                if let Some(token) = CredentialStore::import_github_token_from_cli() {
                    self.handle_action(UiAction::ConnectGitHubToken { token }, ctx);
                } else {
                    self.push_toast(
                        "No CLI Token Found",
                        "No cached GitHub token was found in `gh` CLI or Git Credential Manager. Paste a PAT above.",
                        true,
                    );
                }
            }
            UiAction::RefreshRepositories => {
                if self.state.repos_loading {
                    return;
                }
                self.state.repos_loading = true;
                self.state.repos_error = None;
                self.dispatch_refresh_repos();
            }
            UiAction::SearchGitHubRepositories { query } => {
                let q = query.trim().to_string();
                if q.is_empty() {
                    self.state.github_explore_loading = false;
                    self.state.github_explore_error = None;
                    self.state.github_explore_results.clear();
                    return;
                }
                self.state.github_explore_loading = true;
                self.state.github_explore_error = None;
                let token = self.active_github_token().unwrap_or_default();
                let tx = self.tx.clone();
                self.runtime.spawn(async move {
                    match GitHubClient::new(token) {
                        Ok(client) => match client.search_public_repositories(&q, 30).await {
                            Ok(repos) => {
                                let _ = tx.send(AppEvent::GitHubSearchLoaded(repos));
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::GitHubSearchFailed(e.to_string()));
                            }
                        },
                        Err(e) => {
                            let _ = tx.send(AppEvent::GitHubSearchFailed(e.to_string()));
                        }
                    }
                });
            }
            UiAction::ClearUploadQueue => {
                self.state.upload_queue.clear();
                self.push_toast("Queue Cleared", "Pending queued uploads were removed.", false);
            }
            UiAction::SelectRepository(repo) => {
                self.state.repo_edit_description =
                    repo.description.clone().unwrap_or_default();
                let full_name = repo.full_name.clone();
                let owner = repo.owner.clone();
                let name = repo.name.clone();
                let default_branch = repo.default_branch.clone();
                self.state.editor_branch = default_branch.clone();
                self.state.editor_dir_path.clear();
                self.state.editor_entries.clear();
                self.state.editor_file_path = None;
                self.state.editor_file_sha = None;
                self.state.editor_file_content.clear();
                self.state.editor_loading = true;
                self.state.selected_repo = Some(repo);
                self.state.repo_details_loading = true;
                self.state.repo_branches.clear();
                self.state.repo_workflow_runs.clear();
                self.state.repo_releases.clear();

                let token = self.active_github_token().unwrap_or_default();
                let tx = self.tx.clone();
                self.runtime.spawn(async move {
                    if let Ok(client) = GitHubClient::new(token) {
                        let (branches_res, runs_res, releases_res, contents_res) = tokio::join!(
                            client.list_branches(&owner, &name),
                            client.list_workflow_runs(&owner, &name),
                            client.list_releases(&owner, &name),
                            client.list_repo_contents(&owner, &name, "", &default_branch),
                        );
                        let branches = branches_res.unwrap_or_default();
                        let runs = runs_res
                            .unwrap_or_default()
                            .into_iter()
                            .map(|r| RepoWorkflowRunInfo {
                                name: r.name.unwrap_or_else(|| "Workflow".to_string()),
                                status: r.status.unwrap_or_else(|| "unknown".to_string()),
                                conclusion: r.conclusion,
                                html_url: r.html_url,
                                created_at: r.created_at.format("%Y-%m-%d %H:%M").to_string(),
                            })
                            .collect();
                        let releases = releases_res
                            .unwrap_or_default()
                            .into_iter()
                            .map(|rel| RepoReleaseInfo {
                                tag_name: rel.tag_name,
                                name: rel.name,
                                html_url: rel.html_url,
                                published_at: rel
                                    .published_at
                                    .map(|d| d.format("%Y-%m-%d").to_string()),
                            })
                            .collect();
                        let entries = contents_res
                            .unwrap_or_default()
                            .into_iter()
                            .map(|e| RepoFileEntryInfo {
                                name: e.name,
                                path: e.path,
                                sha: e.sha,
                                size: e.size,
                                is_dir: e.kind == "dir",
                            })
                            .collect();
                        let _ = tx.send(AppEvent::RepoDetailsLoaded {
                            full_name,
                            branches,
                            runs,
                            releases,
                        });
                        let _ = tx.send(AppEvent::RepoContentsLoaded {
                            path: String::new(),
                            entries,
                        });
                    }
                });
            }
            UiAction::LoadRepoContents {
                owner,
                repo,
                path,
                branch,
            } => {
                self.state.editor_loading = true;
                self.state.editor_dir_path = path.clone();
                let token = self.active_github_token().unwrap_or_default();
                let tx = self.tx.clone();
                self.runtime.spawn(async move {
                    if let Ok(client) = GitHubClient::new(token) {
                        match client.list_repo_contents(&owner, &repo, &path, &branch).await {
                            Ok(list) => {
                                let entries = list
                                    .into_iter()
                                    .map(|e| RepoFileEntryInfo {
                                        name: e.name,
                                        path: e.path,
                                        sha: e.sha,
                                        size: e.size,
                                        is_dir: e.kind == "dir",
                                    })
                                    .collect();
                                let _ = tx.send(AppEvent::RepoContentsLoaded { path, entries });
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::Toast {
                                    title: "Browse Failed".into(),
                                    message: e.to_string(),
                                    is_error: true,
                                });
                                let _ = tx.send(AppEvent::RepoContentsLoaded {
                                    path,
                                    entries: Vec::new(),
                                });
                            }
                        }
                    }
                });
            }
            UiAction::OpenRepoFile {
                owner,
                repo,
                path,
                branch,
            } => {
                self.state.editor_loading = true;
                let token = self.active_github_token().unwrap_or_default();
                let tx = self.tx.clone();
                self.runtime.spawn(async move {
                    if let Ok(client) = GitHubClient::new(token) {
                        match client.get_repo_file(&owner, &repo, &path, &branch).await {
                            Ok((content, sha)) => {
                                let _ = tx.send(AppEvent::RepoFileLoaded { path, sha, content });
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::Toast {
                                    title: "Open File Failed".into(),
                                    message: e.to_string(),
                                    is_error: true,
                                });
                            }
                        }
                    }
                });
            }
            UiAction::SaveRepoFile {
                owner,
                repo,
                path,
                branch,
                message,
                content,
                sha,
            } => {
                if self.state.editor_saving {
                    return;
                }
                let Some(token) = self.active_github_token() else {
                    self.push_toast("GitHub Required", "Connect a GitHub account first.", true);
                    return;
                };
                self.state.editor_saving = true;
                let tx = self.tx.clone();
                self.runtime.spawn(async move {
                    match GitHubClient::new(token) {
                        Ok(client) => match client
                            .put_repo_file(
                                &owner,
                                &repo,
                                &path,
                                &branch,
                                &message,
                                &content,
                                sha.as_deref(),
                            )
                            .await
                        {
                            Ok(commit_sha) => {
                                let _ = tx.send(AppEvent::RepoFileSaved { path, commit_sha });
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::Toast {
                                    title: "Save to GitHub Failed".into(),
                                    message: e.to_string(),
                                    is_error: true,
                                });
                            }
                        },
                        Err(e) => error!("GitHub client init failed: {e}"),
                    }
                });
            }
            UiAction::DeleteRepoFile {
                owner,
                repo,
                path,
                branch,
                message,
                sha,
            } => {
                let Some(token) = self.active_github_token() else {
                    self.push_toast("GitHub Required", "Connect a GitHub account first.", true);
                    return;
                };
                self.state.editor_saving = true;
                let tx = self.tx.clone();
                self.runtime.spawn(async move {
                    if let Ok(client) = GitHubClient::new(token) {
                        match client
                            .delete_repo_file(&owner, &repo, &path, &branch, &message, &sha)
                            .await
                        {
                            Ok(_) => {
                                let _ = tx.send(AppEvent::RepoFileDeleted { path });
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::Toast {
                                    title: "Delete File Failed".into(),
                                    message: e.to_string(),
                                    is_error: true,
                                });
                            }
                        }
                    }
                });
            }
            UiAction::RefreshGitHubProfile => {
                let Some(token) = self.active_github_token() else {
                    self.push_toast("GitHub Required", "Connect a GitHub account first.", true);
                    return;
                };
                self.state.gh_profile_loading = true;
                let tx = self.tx.clone();
                self.runtime.spawn(async move {
                    if let Ok(client) = GitHubClient::new(token) {
                        match client.get_user_profile().await {
                            Ok(p) => {
                                let _ = tx.send(AppEvent::GitHubProfileLoaded(
                                    GitHubProfileDraft {
                                        login: p.login,
                                        name: p.name.unwrap_or_default(),
                                        bio: p.bio.unwrap_or_default(),
                                        company: p.company.unwrap_or_default(),
                                        location: p.location.unwrap_or_default(),
                                        blog: p.blog.unwrap_or_default(),
                                        public_repos: p.public_repos,
                                        private_repos: p.owned_private_repos.unwrap_or(0),
                                        followers: p.followers,
                                        following: p.following,
                                        html_url: p.html_url,
                                    },
                                ));
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::GitHubProfileFailed(e.to_string()));
                            }
                        }
                    }
                });
            }
            UiAction::UpdateGitHubProfile {
                name,
                bio,
                company,
                location,
                blog,
            } => {
                let Some(token) = self.active_github_token() else {
                    self.push_toast("GitHub Required", "Connect a GitHub account first.", true);
                    return;
                };
                self.state.gh_profile_saving = true;
                let tx = self.tx.clone();
                self.runtime.spawn(async move {
                    if let Ok(client) = GitHubClient::new(token) {
                        match client
                            .update_user_profile(
                                Some(name.trim()),
                                Some(bio.trim()),
                                Some(company.trim()),
                                Some(location.trim()),
                                Some(blog.trim()),
                            )
                            .await
                        {
                            Ok(p) => {
                                let _ = tx.send(AppEvent::GitHubProfileLoaded(
                                    GitHubProfileDraft {
                                        login: p.login,
                                        name: p.name.unwrap_or_default(),
                                        bio: p.bio.unwrap_or_default(),
                                        company: p.company.unwrap_or_default(),
                                        location: p.location.unwrap_or_default(),
                                        blog: p.blog.unwrap_or_default(),
                                        public_repos: p.public_repos,
                                        private_repos: p.owned_private_repos.unwrap_or(0),
                                        followers: p.followers,
                                        following: p.following,
                                        html_url: p.html_url,
                                    },
                                ));
                                let _ = tx.send(AppEvent::Toast {
                                    title: "Profile Saved".into(),
                                    message: "GitHub profile updated.".into(),
                                    is_error: false,
                                });
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::GitHubProfileFailed(e.to_string()));
                            }
                        }
                    }
                });
            }
            UiAction::UpdateRepository {
                owner,
                repo,
                description,
                private,
            } => {
                let Some(token) = self.active_github_token() else {
                    self.push_toast("GitHub Required", "Connect a GitHub account first.", true);
                    return;
                };
                let tx = self.tx.clone();
                self.runtime.spawn(async move {
                    match GitHubClient::new(token) {
                        Ok(client) => match client
                            .update_repository(
                                &owner,
                                &repo,
                                None,
                                private,
                                description.as_deref(),
                            )
                            .await
                        {
                            Ok(updated) => {
                                let _ = tx.send(AppEvent::RepositoryUpdated(updated));
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::Toast {
                                    title: "Update Repo Failed".into(),
                                    message: e.to_string(),
                                    is_error: true,
                                });
                            }
                        },
                        Err(e) => error!("GitHub client init failed: {e}"),
                    }
                });
            }
            UiAction::CreateRepository(req) => {
                let Some(token) = self.active_github_token() else {
                    self.push_toast("GitHub Required", "Connect a GitHub account first.", true);
                    return;
                };
                let tx = self.tx.clone();
                self.runtime.spawn(async move {
                    match GitHubClient::new(token) {
                        Ok(client) => match client.create_repository(&req).await {
                            Ok(repo) => {
                                let _ = tx.send(AppEvent::RepositoryCreated(repo));
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::Toast {
                                    title: "Create Repo Failed".into(),
                                    message: e.to_string(),
                                    is_error: true,
                                });
                            }
                        },
                        Err(e) => error!("GitHub client init failed: {e}"),
                    }
                });
            }
            UiAction::CloneRepository { repo } => {
                let Some(dest) = rfd::FileDialog::new()
                    .set_title(format!("Clone {}", repo.full_name))
                    .pick_folder()
                else {
                    return;
                };
                let target_dir = dest.join(&repo.name);
                let token = self.active_github_token();
                let tx = self.tx.clone();
                let clone_url = repo.clone_url.clone();
                let full_name = repo.full_name.clone();
                std::thread::spawn(move || {
                    match qletmanage_git::clone_repo(&clone_url, &target_dir, token.as_deref()) {
                        Ok(()) => {
                            let _ = tx.send(AppEvent::Toast {
                                title: "Clone Complete".into(),
                                message: format!("Cloned {full_name}"),
                                is_error: false,
                            });
                            if let Ok(bundle) = load_git_bundle(&target_dir, false) {
                                let _ = tx.send(bundle);
                            }
                        }
                        Err(e) => {
                            let _ = tx.send(AppEvent::Toast {
                                title: "Clone Failed".into(),
                                message: e.to_string(),
                                is_error: true,
                            });
                        }
                    }
                });
            }
            UiAction::DeleteRepository { owner, repo } => {
                let Some(token) = self.active_github_token() else {
                    return;
                };
                let tx = self.tx.clone();
                self.runtime.spawn(async move {
                    if let Ok(client) = GitHubClient::new(token) {
                        match client.delete_repository(&owner, &repo).await {
                            Ok(()) => {
                                let _ =
                                    tx.send(AppEvent::RepositoryDeleted(format!("{owner}/{repo}")));
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::Toast {
                                    title: "Delete Failed".into(),
                                    message: e.to_string(),
                                    is_error: true,
                                });
                            }
                        }
                    }
                });
            }
            UiAction::PickUploadFolder => {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    self.stage_paths(vec![folder]);
                }
            }
            UiAction::PickUploadZip => {
                if let Some(file) = rfd::FileDialog::new()
                    .add_filter("ZIP Archives", &["zip"])
                    .pick_file()
                {
                    self.stage_paths(vec![file]);
                }
            }
            UiAction::PickUploadFiles => {
                if let Some(files) = rfd::FileDialog::new().pick_files() {
                    self.stage_paths(files);
                }
            }
            UiAction::StageDroppedPaths(paths) => {
                if !self.state.staging_busy {
                    self.stage_paths(paths);
                }
            }
            UiAction::ClearStagedUpload => {
                self.state.staged_items.clear();
                self.state.staging_root = None;
                self.last_staging = None;
            }
            UiAction::RunUploadSecurityPreflight => {
                if let Some(root) = self.state.staging_root.clone() {
                    self.run_security_scan(root);
                }
            }
            UiAction::StartUploadAndPush {
                repo_full_name,
                branch,
                commit_message,
                conflict_policy,
                create_new_repo,
            } => {
                let Some(staging) = self.last_staging.clone() else {
                    self.push_toast(
                        "Nothing Staged",
                        "Stage files or a ZIP archive first.",
                        true,
                    );
                    return;
                };
                if self.state.upload_busy {
                    let target_key = format!("{}@{}", repo_full_name, branch);
                    let dup_active = self
                        .state
                        .active_upload_job
                        .as_ref()
                        .is_some_and(|j| {
                            j.destination_repo == repo_full_name && j.destination_branch == branch
                        });
                    let dup_queued = self
                        .state
                        .upload_queue
                        .iter()
                        .any(|q| q.repo_full_name == repo_full_name && q.branch == branch);
                    if dup_active || dup_queued {
                        self.push_toast(
                            "Duplicate Upload Ignored",
                            format!("{target_key} is already active or queued."),
                            false,
                        );
                    } else {
                        self.state.upload_queue.push(QueuedUpload {
                            repo_full_name: repo_full_name.clone(),
                            branch: branch.clone(),
                            commit_message,
                            conflict_policy,
                            create_new_repo,
                        });
                        self.push_toast(
                            "Added to Upload Queue",
                            format!("Queued {target_key} (#{})", self.state.upload_queue.len()),
                            false,
                        );
                    }
                    return;
                }
                let Some(token) = self.active_github_token() else {
                    self.push_toast("GitHub Required", "Connect a GitHub account first.", true);
                    return;
                };
                let Some(acc) = self.state.active_account().cloned() else {
                    return;
                };
                self.state.upload_busy = true;
                let tx = self.tx.clone();
                let total_files = staging.included_count;
                let total_bytes = staging.included_bytes;
                let work_base = self.paths.cache_dir.join("upload_repos");

                self.runtime.spawn(async move {
                    let mut job = UploadJob {
                        id: QletManageApp::next_id("job"),
                        title: format!("Upload to {repo_full_name}"),
                        destination_repo: repo_full_name.clone(),
                        destination_branch: branch.clone(),
                        total_files,
                        processed_files: 0,
                        total_bytes,
                        transferred_bytes: 0,
                        bytes_per_sec: None,
                        eta_seconds: None,
                        state: UploadJobState::Preparing,
                        error_message: None,
                        commit_sha: None,
                        created_at: Utc::now(),
                        updated_at: Utc::now(),
                    };
                    let _ = tx.send(AppEvent::UploadJobUpdated(job.clone()));

                    let client = match GitHubClient::new(token.clone()) {
                        Ok(c) => c,
                        Err(e) => {
                            job.state = UploadJobState::Failed;
                            job.error_message = Some(e.to_string());
                            let _ = tx.send(AppEvent::UploadJobUpdated(job));
                            return;
                        }
                    };

                    let repo = if let Some(req) = create_new_repo {
                        match client.create_repository(&req).await {
                            Ok(r) => {
                                let _ = tx.send(AppEvent::RepositoryCreated(r.clone()));
                                r
                            }
                            Err(e) => {
                                job.state = UploadJobState::Failed;
                                job.error_message = Some(e.to_string());
                                let _ = tx.send(AppEvent::UploadJobUpdated(job));
                                return;
                            }
                        }
                    } else {
                        let repos = client.list_repositories(100).await.unwrap_or_default();
                        match repos.into_iter().find(|r| r.full_name == repo_full_name) {
                            Some(r) => r,
                            None => {
                                job.state = UploadJobState::Failed;
                                job.error_message = Some("Destination repository not found".into());
                                let _ = tx.send(AppEvent::UploadJobUpdated(job));
                                return;
                            }
                        }
                    };

                    let repo_dir = work_base.join(&repo.owner).join(&repo.name);
                    if repo_dir.exists() {
                        let _ = std::fs::remove_dir_all(&repo_dir);
                    }
                    let _ = std::fs::create_dir_all(&work_base);

                    if qletmanage_git::clone_repo(&repo.clone_url, &repo_dir, Some(&token)).is_ok()
                    {
                        if let Err(e) =
                            qletmanage_git::ensure_branch_checked_out(&repo_dir, &branch)
                        {
                            job.state = UploadJobState::Failed;
                            job.error_message = Some(e.to_string());
                            let _ = tx.send(AppEvent::UploadJobUpdated(job));
                            return;
                        }
                    } else {
                        let _ = qletmanage_git::init_repo(&repo_dir, Some(&branch));
                        let _ = qletmanage_git::ensure_remote(&repo_dir, "origin", &repo.clone_url);
                    }

                    job.state = UploadJobState::Committing;
                    let _ = tx.send(AppEvent::UploadJobUpdated(job.clone()));

                    match copy_staged_to_repo(&staging, &repo_dir, conflict_policy) {
                        Ok((copied, _skipped)) => {
                            job.processed_files = copied;
                            job.transferred_bytes = total_bytes;
                        }
                        Err(e) => {
                            job.state = UploadJobState::Failed;
                            job.error_message = Some(e.to_string());
                            let _ = tx.send(AppEvent::UploadJobUpdated(job));
                            return;
                        }
                    }

                    if let Err(e) = qletmanage_git::stage_all(&repo_dir) {
                        job.state = UploadJobState::Failed;
                        job.error_message = Some(e.to_string());
                        let _ = tx.send(AppEvent::UploadJobUpdated(job));
                        return;
                    }

                    let email = format!("{}@users.noreply.github.com", acc.username);
                    let sha = match qletmanage_git::commit(
                        &repo_dir,
                        &commit_message,
                        &acc.username,
                        &email,
                    ) {
                        Ok(s) => s,
                        Err(e) => {
                            job.state = UploadJobState::Failed;
                            job.error_message = Some(e.to_string());
                            let _ = tx.send(AppEvent::UploadJobUpdated(job));
                            return;
                        }
                    };

                    job.state = UploadJobState::Pushing;
                    let _ = tx.send(AppEvent::UploadJobUpdated(job.clone()));

                    if let Err(e) =
                        qletmanage_git::push_branch(&repo_dir, "origin", &branch, Some(&token))
                    {
                        job.state = UploadJobState::Failed;
                        job.error_message = Some(e.to_string());
                        let _ = tx.send(AppEvent::UploadJobUpdated(job));
                        return;
                    }

                    job.state = UploadJobState::Verifying;
                    let _ = tx.send(AppEvent::UploadJobUpdated(job.clone()));

                    match client
                        .verify_remote_commit(&repo.owner, &repo.name, &sha)
                        .await
                    {
                        Ok(verified) => {
                            job.commit_sha = Some(verified.sha);
                            job.state = UploadJobState::Completed;
                            job.updated_at = Utc::now();
                            let _ = tx.send(AppEvent::UploadJobUpdated(job));
                            let _ = tx.send(AppEvent::Toast {
                                title: "Upload Verified".into(),
                                message: format!("Pushed and verified on {}", repo.full_name),
                                is_error: false,
                            });
                        }
                        Err(e) => {
                            job.commit_sha = Some(sha);
                            job.state = UploadJobState::Completed;
                            job.error_message = Some(format!("Pushed, remote verify note: {e}"));
                            let _ = tx.send(AppEvent::UploadJobUpdated(job));
                        }
                    }
                });
            }
            UiAction::PickGitRepoFolder => {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    self.state.active_git_repo_path = Some(folder.clone());
                    self.refresh_git_repo(&folder);
                }
            }
            UiAction::RefreshGitStatus => {
                if let Some(p) = self.state.active_git_repo_path.clone() {
                    self.refresh_git_repo(&p);
                }
            }
            UiAction::StageGitFile { path } => {
                if let Some(repo) = self.state.active_git_repo_path.clone() {
                    let _ = qletmanage_git::stage_file(&repo, &path);
                    self.refresh_git_repo(&repo);
                }
            }
            UiAction::UnstageGitFile { path } => {
                if let Some(repo) = self.state.active_git_repo_path.clone() {
                    let _ = qletmanage_git::unstage_file(&repo, &path);
                    self.refresh_git_repo(&repo);
                }
            }
            UiAction::StageAllGitFiles => {
                if let Some(repo) = self.state.active_git_repo_path.clone() {
                    let _ = qletmanage_git::stage_all(&repo);
                    self.refresh_git_repo(&repo);
                }
            }
            UiAction::CommitGitChanges { message } => {
                if let Some(repo) = self.state.active_git_repo_path.clone() {
                    let name = self
                        .state
                        .active_account()
                        .map(|a| a.username.clone())
                        .unwrap_or_else(|| "QletManage User".to_string());
                    let email = format!("{name}@users.noreply.github.com");
                    match qletmanage_git::commit(&repo, &message, &name, &email) {
                        Ok(sha) => {
                            self.state.git_commit_message.clear();
                            let short: String = sha.chars().take(7).collect();
                            self.push_toast("Committed", format!("Created {short}"), false);
                            self.log_activity("git", "Committed changes", &sha, "success");
                            self.refresh_git_repo(&repo);
                        }
                        Err(e) => self.push_toast("Commit Failed", e.to_string(), true),
                    }
                }
            }
            UiAction::FetchGitRemote => {
                if let Some(repo) = self.state.active_git_repo_path.clone() {
                    let tok = self.active_github_token();
                    match qletmanage_git::fetch_remote(&repo, "origin", tok.as_deref()) {
                        Ok(()) => {
                            self.push_toast("Fetch Complete", "Fetched from origin", false);
                            self.refresh_git_repo(&repo);
                        }
                        Err(e) => self.push_toast("Fetch Failed", e.to_string(), true),
                    }
                }
            }
            UiAction::PullGitRemote => {
                if let Some(repo) = self.state.active_git_repo_path.clone() {
                    let tok = self.active_github_token();
                    let branch = self
                        .state
                        .git_branches
                        .iter()
                        .find(|b| b.is_head)
                        .map(|b| b.name.clone())
                        .unwrap_or_else(|| "main".to_string());
                    match qletmanage_git::pull_fast_forward(
                        &repo,
                        "origin",
                        &branch,
                        tok.as_deref(),
                    ) {
                        Ok(()) => {
                            self.push_toast("Pull Complete", format!("Updated {branch}"), false);
                            self.refresh_git_repo(&repo);
                        }
                        Err(e) => self.push_toast("Pull Failed", e.to_string(), true),
                    }
                }
            }
            UiAction::PushGitRemote => {
                if let Some(repo) = self.state.active_git_repo_path.clone() {
                    let tok = self.active_github_token();
                    let branch = self
                        .state
                        .git_branches
                        .iter()
                        .find(|b| b.is_head)
                        .map(|b| b.name.clone())
                        .unwrap_or_else(|| "main".to_string());
                    match qletmanage_git::push_branch(&repo, "origin", &branch, tok.as_deref()) {
                        Ok(()) => {
                            self.push_toast("Push Complete", format!("Pushed {branch}"), false);
                            self.log_activity("git", "Pushed branch", &branch, "success");
                        }
                        Err(e) => self.push_toast("Push Failed", e.to_string(), true),
                    }
                }
            }
            UiAction::CreateGitBranch { name } => {
                if let Some(repo) = self.state.active_git_repo_path.clone() {
                    match qletmanage_git::create_and_checkout_branch(&repo, &name) {
                        Ok(()) => {
                            self.state.new_branch_name.clear();
                            self.refresh_git_repo(&repo);
                        }
                        Err(e) => self.push_toast("Branch Failed", e.to_string(), true),
                    }
                }
            }
            UiAction::CheckoutGitBranch { name } => {
                if let Some(repo) = self.state.active_git_repo_path.clone() {
                    match qletmanage_git::checkout_branch(&repo, &name) {
                        Ok(()) => self.refresh_git_repo(&repo),
                        Err(e) => self.push_toast("Checkout Failed", e.to_string(), true),
                    }
                }
            }
            UiAction::VerifyRemoteCommit { sha } => {
                let Some(token) = self.active_github_token() else {
                    self.push_toast("GitHub Required", "Connect GitHub first.", true);
                    return;
                };
                let Some(repo) = self
                    .state
                    .repositories
                    .get(self.state.upload_repo_idx)
                    .cloned()
                else {
                    self.push_toast("Select Repo", "Select a repository first.", true);
                    return;
                };
                let tx = self.tx.clone();
                self.runtime.spawn(async move {
                    if let Ok(client) = GitHubClient::new(token) {
                        match client
                            .verify_remote_commit(&repo.owner, &repo.name, &sha)
                            .await
                        {
                            Ok(c) => {
                                let _ = tx.send(AppEvent::RemoteCommitVerified(c.short_sha));
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::Toast {
                                    title: "Verify Failed".into(),
                                    message: e.to_string(),
                                    is_error: true,
                                });
                            }
                        }
                    }
                });
            }
            UiAction::RunLocalSecurityScan { path } => self.run_security_scan(path),
            UiAction::RunVirusTotalHashLookup { sha256, .. } => {
                let Ok(Some(vt_key)) = CredentialStore::get_virustotal_key() else {
                    self.push_toast(
                        "VirusTotal Key Missing",
                        "Configure your VirusTotal API key in Settings.",
                        true,
                    );
                    return;
                };
                let tx = self.tx.clone();
                self.runtime.spawn(async move {
                    match VirusTotalClient::new(&vt_key) {
                        Ok(vt) => match vt.lookup_hash(&sha256).await {
                            Ok(verdict) => {
                                let _ = tx.send(AppEvent::VirusTotalResult(verdict));
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::Toast {
                                    title: "VirusTotal Error".into(),
                                    message: e.to_string(),
                                    is_error: true,
                                });
                            }
                        },
                        Err(e) => {
                            let _ = tx.send(AppEvent::Toast {
                                title: "VirusTotal Key Error".into(),
                                message: e.to_string(),
                                is_error: true,
                            });
                        }
                    }
                });
            }
            UiAction::SubmitFileToVirusTotalWithConsent { path, has_secrets } => {
                if has_secrets {
                    self.push_toast(
                        "Upload Blocked",
                        "File contains detected secrets. Remove secrets before submitting to VirusTotal.",
                        true,
                    );
                    return;
                }
                if !self.state.settings.allow_vt_file_upload_with_prompt {
                    self.push_toast(
                        "Upload Disabled",
                        "VirusTotal file upload is disabled in Settings.",
                        true,
                    );
                    return;
                }
                let Ok(Some(vt_key)) = CredentialStore::get_virustotal_key() else {
                    self.push_toast(
                        "VirusTotal Key Missing",
                        "Configure your VirusTotal API key in Settings.",
                        true,
                    );
                    return;
                };
                let tx = self.tx.clone();
                let db = self.db.clone();
                self.runtime.spawn(async move {
                    match VirusTotalClient::new(&vt_key) {
                        Ok(vt) => match vt.submit_file_with_consent(&path, true).await {
                            Ok(analysis_id) => {
                                let rec = ActivityRecord {
                                    id: QletManageApp::next_id("act"),
                                    kind: "security".to_string(),
                                    summary: "Submitted file to VirusTotal".to_string(),
                                    detail: format!(
                                        "{} (analysis {})",
                                        path.display(),
                                        analysis_id
                                    ),
                                    status: "success".to_string(),
                                    timestamp: Utc::now(),
                                };
                                let _ = db.insert_activity(&rec);
                                let _ = tx.send(AppEvent::ActivityLogged(rec));
                                let _ = tx.send(AppEvent::Toast {
                                    title: "VirusTotal Submitted".into(),
                                    message: format!("Analysis queued: {analysis_id}"),
                                    is_error: false,
                                });
                            }
                            Err(e) => {
                                let _ = tx.send(AppEvent::Toast {
                                    title: "VirusTotal Upload Failed".into(),
                                    message: e.to_string(),
                                    is_error: true,
                                });
                            }
                        },
                        Err(e) => {
                            let _ = tx.send(AppEvent::Toast {
                                title: "VirusTotal Key Error".into(),
                                message: e.to_string(),
                                is_error: true,
                            });
                        }
                    }
                });
            }
            UiAction::ExportSecurityReport => {
                if let Some(save_path) = rfd::FileDialog::new()
                    .set_file_name("qletmanage-security-report.md")
                    .save_file()
                {
                    let md = export_findings_markdown(&self.state.security_findings);
                    if let Err(e) = std::fs::write(&save_path, md) {
                        self.push_toast("Export Failed", e.to_string(), true);
                    } else {
                        self.push_toast("Report Exported", save_path.display().to_string(), false);
                    }
                }
            }
            UiAction::PickAnalyzerFolder => {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    self.run_project_analysis(folder);
                }
            }
            UiAction::RunProjectAnalysis { path } => self.run_project_analysis(path),
            UiAction::SaveAnalyzerFile { path, content } => {
                if let Err(e) = std::fs::write(&path, content) {
                    self.push_toast("Save Failed", e.to_string(), true);
                } else {
                    self.push_toast("Saved", path.display().to_string(), false);
                }
            }
            UiAction::SaveVirusTotalKey { api_key } => {
                match CredentialStore::set_virustotal_key(&api_key) {
                    Ok(()) => {
                        self.state.settings.virustotal_configured = true;
                        let _ = self.db.save_settings(&self.state.settings);
                        self.push_toast("VirusTotal Saved", "API key stored in OS keyring.", false);
                    }
                    Err(e) => self.push_toast("Keyring Error", e.to_string(), true),
                }
            }
            UiAction::DeleteVirusTotalKey => {
                let _ = CredentialStore::delete_virustotal_key();
                self.state.settings.virustotal_configured = false;
                let _ = self.db.save_settings(&self.state.settings);
                self.push_toast("VirusTotal Removed", "API key cleared.", false);
            }
            UiAction::SaveSettings(settings) => {
                self.state.settings = settings.clone();
                self.state.staging_dir_input = settings.staging_dir.display().to_string();
                if let Err(e) = self.db.save_settings(&settings) {
                    self.push_toast("Save Settings Failed", e.to_string(), true);
                } else {
                    self.push_toast("Settings Saved", "Preferences updated.", false);
                }
            }
            UiAction::PickStagingFolder => {
                if let Some(folder) = rfd::FileDialog::new()
                    .set_title("Select Staging Directory")
                    .pick_folder()
                {
                    self.state.settings.staging_dir = folder.clone();
                    self.state.staging_dir_input = folder.display().to_string();
                    let _ = self.db.save_settings(&self.state.settings);
                    self.push_toast(
                        "Staging Directory Updated",
                        folder.display().to_string(),
                        false,
                    );
                }
            }
            UiAction::SetAutoStartup(enabled) => {
                match set_auto_startup(enabled) {
                    Ok(()) => {
                        self.state.settings.launch_at_startup = enabled;
                        let _ = self.db.save_settings(&self.state.settings);
                        self.push_toast(
                            "Startup Updated",
                            if enabled {
                                "QletManage will launch at system startup."
                            } else {
                                "Auto-startup disabled."
                            },
                            false,
                        );
                    }
                    Err(e) => {
                        self.state.settings.launch_at_startup = !enabled;
                        self.push_toast("Startup Error", e.to_string(), true);
                    }
                }
            }
            UiAction::HideToTray => {
                IS_HIDDEN.store(true, Ordering::SeqCst);
                if let Some(tray) = &self.tray {
                    tray.toggle_item.set_text("Show QletManage");
                }
                win32_set_window_visible(false);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
            UiAction::UninstallApp { remove_all_data } => {
                let _ = set_auto_startup(false);
                if remove_all_data {
                    for acc in &self.state.accounts {
                        let _ = CredentialStore::delete_github_token(&acc.id);
                    }
                    let _ = CredentialStore::delete_virustotal_key();
                    let _ = std::fs::remove_dir_all(&self.state.settings.staging_dir);
                    let _ = std::fs::remove_dir_all(&self.paths.cache_dir);
                    let _ = std::fs::remove_dir_all(&self.paths.config_dir);
                    let _ = std::fs::remove_dir_all(&self.paths.data_dir);
                }
                if let Ok(exe) = std::env::current_exe() {
                    if let Some(dir) = exe.parent() {
                        let unins = dir.join("unins000.exe");
                        if unins.exists() {
                            let _ = std::process::Command::new(unins).spawn();
                        }
                    }
                }
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            UiAction::ToggleTheme => {
                self.state.system_is_dark = is_system_dark_mode();
                self.state.settings.appearance_mode = match self.state.settings.appearance_mode {
                    AppearanceMode::System => AppearanceMode::Light,
                    AppearanceMode::Light => AppearanceMode::Dark,
                    AppearanceMode::Dark => AppearanceMode::System,
                };
                let _ = self.db.save_settings(&self.state.settings);
            }
            UiAction::OpenInExplorer(path) => {
                let _ = std::fs::create_dir_all(&path);
                let res = if cfg!(target_os = "windows") {
                    std::process::Command::new("explorer").arg(&path).spawn()
                } else if cfg!(target_os = "macos") {
                    std::process::Command::new("open").arg(&path).spawn()
                } else {
                    std::process::Command::new("xdg-open").arg(&path).spawn()
                };
                if let Err(e) = res {
                    self.push_toast("Open Folder Failed", e.to_string(), true);
                }
            }
            UiAction::OpenUrl(url) => {
                if !is_safe_external_url(&url) {
                    self.push_toast(
                        "Blocked Unsafe URL",
                        "Only clean https:// URLs without shell/control characters can be opened.",
                        true,
                    );
                    return;
                }
                let res = if cfg!(target_os = "windows") {
                    std::process::Command::new("rundll32")
                        .args(["url.dll,FileProtocolHandler", &url])
                        .spawn()
                } else if cfg!(target_os = "macos") {
                    std::process::Command::new("open").arg(&url).spawn()
                } else {
                    std::process::Command::new("xdg-open").arg(&url).spawn()
                };
                if let Err(e) = res {
                    self.push_toast("Open Browser Failed", e.to_string(), true);
                }
            }
            UiAction::ToggleGitDiffStaged(staged) => {
                if let Some(repo) = self.state.active_git_repo_path.clone() {
                    if let Ok(diff) = qletmanage_git::diff_text(&repo, staged) {
                        self.state.git_diff_text = diff;
                    }
                }
            }
            UiAction::SuggestCommitMessage { for_upload } => {
                if for_upload {
                    let files: Vec<&str> = self
                        .state
                        .staged_items
                        .iter()
                        .filter(|i| !i.excluded)
                        .map(|i| i.relative_path.as_str())
                        .collect();
                    let msg = if files.is_empty() {
                        "chore: update project files".to_string()
                    } else if files.len() == 1 {
                        format!("feat: add {}", files[0])
                    } else {
                        format!(
                            "feat: publish {} project files ({}, ...)",
                            files.len(),
                            files[0]
                        )
                    };
                    self.state.upload_commit_msg = msg;
                } else {
                    let staged: Vec<&str> = self
                        .state
                        .git_statuses
                        .iter()
                        .filter(|s| s.staged)
                        .map(|s| s.path.as_str())
                        .collect();
                    let msg = if staged.is_empty() {
                        "chore: update workspace".to_string()
                    } else if staged.len() == 1 {
                        format!("chore: update {}", staged[0])
                    } else {
                        format!("feat: update {} files ({}, ...)", staged.len(), staged[0])
                    };
                    self.state.git_commit_message = msg;
                }
            }
            UiAction::SaveAutomationRule(rule) => {
                if let Err(e) = self.db.save_automation_rule(&rule) {
                    self.push_toast("Save Rule Failed", e.to_string(), true);
                } else {
                    if let Some(existing) = self
                        .state
                        .automation_rules
                        .iter_mut()
                        .find(|r| r.id == rule.id)
                    {
                        *existing = rule.clone();
                    } else {
                        self.state.automation_rules.push(rule.clone());
                    }
                    self.push_toast("Rule Saved", rule.name, false);
                }
            }
            UiAction::CheckForUpdates => {
                let tx = self.tx.clone();
                let repo_slug = self.state.settings.update_repo.clone();
                self.state.update_status_text = Some("Checking GitHub Releases...".to_string());
                self.state.update_release_url = None;
                self.runtime.spawn(async move {
                    let (owner, repo) = repo_slug.split_once('/').unwrap_or(("ug88", "QletManage"));
                    let current = env!("CARGO_PKG_VERSION");
                    match qletmanage_github::check_latest_release(
                        "https://api.github.com",
                        owner,
                        repo,
                        current,
                    )
                    .await
                    {
                        Ok(info) => {
                            let msg = if info.update_available {
                                format!(
                                    "Update available: {} (current v{current}) — {}",
                                    info.latest_tag, info.release_name
                                )
                            } else {
                                format!("QletManage v{current} is up to date ({})", info.release_name)
                            };
                            let _ = tx.send(AppEvent::UpdateCheckResult {
                                message: msg,
                                release_url: Some(info.html_url),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(AppEvent::UpdateCheckResult {
                                message: format!("Update check failed: {e}"),
                                release_url: None,
                            });
                        }
                    }
                });
            }
            UiAction::CompleteOnboarding { .. } => {
                self.state.settings.first_run_completed = true;
                let _ = self.db.save_settings(&self.state.settings);
            }
            UiAction::MarkAllNotificationsRead => {
                for n in &mut self.state.notifications {
                    n.read = true;
                }
            }
        }
        ctx.request_repaint();
    }

    fn stage_paths(&mut self, paths: Vec<PathBuf>) {
        self.state.staging_busy = true;
        let staging_dir = self.state.settings.staging_dir.join(Self::next_id("stage"));
        let ex = ExclusionConfig {
            max_file_size_bytes: self.state.settings.max_file_size_mb * 1024 * 1024,
            ..Default::default()
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || match stage_inputs(&paths, &staging_dir, &ex) {
            Ok(summary) => {
                let _ = tx.send(AppEvent::StagingReady(summary));
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Toast {
                    title: "Staging Failed".into(),
                    message: e.to_string(),
                    is_error: true,
                });
            }
        });
    }

    fn refresh_git_repo(&self, repo_path: &PathBuf) {
        let p = repo_path.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || match load_git_bundle(&p, false) {
            Ok(ev) => {
                let _ = tx.send(ev);
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Toast {
                    title: "Git Error".into(),
                    message: e.to_string(),
                    is_error: true,
                });
            }
        });
    }

    fn run_security_scan(&mut self, path: PathBuf) {
        self.state.security_busy = true;
        let opts = ScanOptions {
            max_file_size_bytes: self.state.settings.max_file_size_mb * 1024 * 1024,
            ..Default::default()
        };
        let tx = self.tx.clone();
        let db = self.db.clone();
        std::thread::spawn(move || match scan_directory(&path, &opts) {
            Ok(findings) => {
                for f in &findings {
                    let _ = db.save_finding(f);
                }
                let _ = tx.send(AppEvent::SecurityScanFinished(findings));
            }
            Err(e) => {
                let _ = tx.send(AppEvent::SecurityScanFailed(e.to_string()));
            }
        });
    }

    fn run_project_analysis(&self, path: PathBuf) {
        let tx = self.tx.clone();
        std::thread::spawn(move || match analyze_project(&path) {
            Ok(res) => {
                let _ = tx.send(AppEvent::ProjectAnalyzed(AnalyzerDraftState {
                    target_dir: path.display().to_string(),
                    project_name: res.project_name,
                    ecosystems: res
                        .ecosystems
                        .iter()
                        .map(|e| e.label().to_string())
                        .collect(),
                    manifests: res.manifests,
                    generated_folders: res.generated_folders,
                    has_git: res.has_git,
                    has_readme: res.has_readme,
                    has_license: res.has_license,
                    has_gitignore: res.has_gitignore,
                    total_files: res.total_files,
                    total_bytes: res.total_bytes,
                    gitignore_draft: res.suggested_gitignore,
                    readme_draft: res.suggested_readme,
                }));
            }
            Err(e) => {
                let _ = tx.send(AppEvent::Toast {
                    title: "Analysis Failed".into(),
                    message: e.to_string(),
                    is_error: true,
                });
            }
        });
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                AppEvent::Toast {
                    title,
                    message,
                    is_error,
                } => {
                    if is_error {
                        self.state.staging_busy = false;
                        self.state.security_busy = false;
                        self.state.upload_busy = false;
                    }
                    self.push_toast(title, message, is_error);
                }
                AppEvent::AccountConnected { account, token } => {
                    self.cached_github_token = Some(token);
                    self.state.accounts = self.db.list_accounts().unwrap_or_default();
                    self.state.connection_state = ConnectionState::Online;
                    self.push_toast(
                        "GitHub Connected",
                        format!("Signed in as @{}", account.username),
                        false,
                    );
                    self.log_activity(
                        "github",
                        "Connected GitHub account",
                        &account.username,
                        "success",
                    );
                    self.dispatch_refresh_repos();
                }
                AppEvent::AccountConnectFailed(err) => {
                    self.state.connection_state = if self.state.active_account().is_some() {
                        ConnectionState::Online
                    } else {
                        ConnectionState::Error
                    };
                    self.push_toast("GitHub Auth Failed", err, true);
                }
                AppEvent::RepositoriesLoaded { repos, orgs } => {
                    self.state.repos_loading = false;
                    self.state.repos_error = None;
                    self.state.repositories = repos;
                    self.state.repo_orgs = orgs;
                }
                AppEvent::RepositoriesFailed(err) => {
                    self.state.repos_loading = false;
                    self.state.repos_error = Some(err.clone());
                    self.push_toast("Repositories Sync Failed", err, true);
                }
                AppEvent::RepoDetailsLoaded {
                    full_name,
                    branches,
                    runs,
                    releases,
                } => {
                    if self
                        .state
                        .selected_repo
                        .as_ref()
                        .is_some_and(|r| r.full_name == full_name)
                    {
                        self.state.repo_details_loading = false;
                        self.state.repo_branches = branches;
                        self.state.repo_workflow_runs = runs;
                        self.state.repo_releases = releases;
                    }
                }
                AppEvent::RepositoryUpdated(updated) => {
                    if let Some(slot) = self
                        .state
                        .repositories
                        .iter_mut()
                        .find(|r| r.full_name == updated.full_name)
                    {
                        *slot = updated.clone();
                    }
                    if self
                        .state
                        .selected_repo
                        .as_ref()
                        .is_some_and(|r| r.full_name == updated.full_name)
                    {
                        self.state.selected_repo = Some(updated.clone());
                    }
                    self.push_toast("Repository Updated", updated.full_name, false);
                }
                AppEvent::RepositoryCreated(repo) => {
                    self.push_toast("Repository Created", repo.full_name.clone(), false);
                    self.log_activity("github", "Created repository", &repo.full_name, "success");
                    self.state.repositories.insert(0, repo);
                }
                AppEvent::RepositoryDeleted(full_name) => {
                    self.state.repositories.retain(|r| r.full_name != full_name);
                    self.push_toast("Repository Deleted", full_name.clone(), false);
                    self.log_activity("github", "Deleted repository", &full_name, "success");
                }
                AppEvent::StagingReady(summary) => {
                    self.state.staging_busy = false;
                    let staging_root = summary.staging_root.clone();
                    self.state.staging_root = Some(staging_root.clone());
                    self.state.staged_items = summary.items.clone();
                    self.last_staging = Some(summary.clone());
                    self.push_toast(
                        "Files Staged",
                        format!(
                            "{} included, {} excluded",
                            summary.included_count, summary.excluded_count
                        ),
                        false,
                    );
                    self.log_activity(
                        "upload",
                        "Staged upload items",
                        &format!("{} files", summary.included_count),
                        "success",
                    );
                    let auto_scan =
                        self.state.automation_rules.iter().any(|r| {
                            r.enabled && r.run_secret_scan && r.trigger == "On Stage / Drop"
                        });
                    if auto_scan {
                        self.run_security_scan(staging_root);
                    }
                }
                AppEvent::UploadJobUpdated(job) => {
                    let finished = matches!(
                        job.state,
                        UploadJobState::Completed
                            | UploadJobState::Failed
                            | UploadJobState::Cancelled
                    );
                    if finished {
                        self.state.upload_busy = false;
                    }
                    self.state.active_upload_job = Some(job);
                    if finished && !self.state.upload_queue.is_empty() {
                        let next = self.state.upload_queue.remove(0);
                        self.handle_action(
                            UiAction::StartUploadAndPush {
                                repo_full_name: next.repo_full_name,
                                branch: next.branch,
                                commit_message: next.commit_message,
                                conflict_policy: next.conflict_policy,
                                create_new_repo: next.create_new_repo,
                            },
                            ctx,
                        );
                    }
                }
                AppEvent::GitHubSearchLoaded(repos) => {
                    self.state.github_explore_loading = false;
                    self.state.github_explore_error = None;
                    self.state.github_explore_results = repos;
                }
                AppEvent::GitHubSearchFailed(err) => {
                    self.state.github_explore_loading = false;
                    self.state.github_explore_error = Some(err);
                }
                AppEvent::RepoContentsLoaded { path, entries } => {
                    self.state.editor_loading = false;
                    self.state.editor_dir_path = path;
                    self.state.editor_entries = entries;
                }
                AppEvent::RepoFileLoaded { path, sha, content } => {
                    self.state.editor_loading = false;
                    self.state.editor_file_path = Some(path.clone());
                    self.state.editor_file_sha = Some(sha);
                    self.state.editor_file_content = content;
                    self.state.editor_commit_message = format!("Update {path}");
                }
                AppEvent::RepoFileSaved { path, commit_sha } => {
                    self.state.editor_saving = false;
                    let short: String = commit_sha.chars().take(7).collect();
                    self.push_toast(
                        "Saved to GitHub",
                        format!("{path} committed ({short})"),
                        false,
                    );
                    self.log_activity("github", "Committed file via Editor", &path, "success");
                    if let Some(repo) = self.state.selected_repo.clone() {
                        let branch = self.state.editor_branch.clone();
                        let dir = self.state.editor_dir_path.clone();
                        self.handle_action(
                            UiAction::OpenRepoFile {
                                owner: repo.owner.clone(),
                                repo: repo.name.clone(),
                                path,
                                branch: branch.clone(),
                            },
                            ctx,
                        );
                        self.handle_action(
                            UiAction::LoadRepoContents {
                                owner: repo.owner,
                                repo: repo.name,
                                path: dir,
                                branch,
                            },
                            ctx,
                        );
                    }
                }
                AppEvent::RepoFileDeleted { path } => {
                    self.state.editor_saving = false;
                    self.state.editor_file_path = None;
                    self.state.editor_file_sha = None;
                    self.state.editor_file_content.clear();
                    self.push_toast("File Deleted", path.clone(), false);
                    if let Some(repo) = self.state.selected_repo.clone() {
                        let branch = self.state.editor_branch.clone();
                        let dir = self.state.editor_dir_path.clone();
                        self.handle_action(
                            UiAction::LoadRepoContents {
                                owner: repo.owner,
                                repo: repo.name,
                                path: dir,
                                branch,
                            },
                            ctx,
                        );
                    }
                }
                AppEvent::GitHubProfileLoaded(profile) => {
                    self.state.gh_profile_loading = false;
                    self.state.gh_profile_saving = false;
                    self.state.gh_profile = profile;
                }
                AppEvent::GitHubProfileFailed(err) => {
                    self.state.gh_profile_loading = false;
                    self.state.gh_profile_saving = false;
                    self.push_toast("Profile Error", err, true);
                }
                AppEvent::GitRefreshed {
                    repo_path,
                    statuses,
                    diff_text,
                    branches,
                    commits,
                } => {
                    self.state.active_git_repo_path = Some(repo_path);
                    self.state.git_statuses = statuses;
                    self.state.git_diff_text = diff_text;
                    self.state.git_branches = branches;
                    self.state.git_commits = commits;
                }
                AppEvent::RemoteCommitVerified(short_sha) => {
                    self.state.verified_remote_commit = Some(short_sha);
                }
                AppEvent::SecurityScanFinished(findings) => {
                    self.state.security_busy = false;
                    let count = findings.len();
                    self.state.security_findings = findings;
                    self.push_toast(
                        "Security Scan Complete",
                        format!("{count} finding(s) detected"),
                        count > 0,
                    );
                    if count > 0 {
                        self.state.notifications.insert(
                            0,
                            NotificationItem {
                                id: Self::next_id("notif"),
                                severity: Severity::High,
                                title: "Security Scan Findings".into(),
                                message: format!("{count} potential security item(s) flagged."),
                                read: false,
                                created_at: Utc::now(),
                            },
                        );
                    }
                }
                AppEvent::SecurityScanFailed(err) => {
                    self.state.security_busy = false;
                    self.push_toast("Security Scan Failed", err, true);
                }
                AppEvent::VirusTotalResult(verdict) => {
                    self.push_toast("VirusTotal Lookup", verdict.message.clone(), false);
                    self.state.vt_verdicts.insert(0, verdict);
                }
                AppEvent::ProjectAnalyzed(draft) => {
                    self.state.analyzer = draft;
                    self.push_toast("Project Analyzed", "Drafts ready for review.", false);
                }
                AppEvent::UpdateCheckResult {
                    message,
                    release_url,
                } => {
                    self.state.update_status_text = Some(message);
                    self.state.update_release_url = release_url;
                }
                AppEvent::ActivityLogged(rec) => {
                    self.state.activities.insert(0, rec);
                }
            }
        }
    }
}

fn load_git_bundle(repo_path: &PathBuf, staged: bool) -> qletmanage_core::Result<AppEvent> {
    let statuses = qletmanage_git::status(repo_path)?;
    let diff_text = qletmanage_git::diff_text(repo_path, staged)?;
    let branches = qletmanage_git::list_branches(repo_path)?;
    let commits = qletmanage_git::list_commits(repo_path, 30)?;
    Ok(AppEvent::GitRefreshed {
        repo_path: repo_path.clone(),
        statuses,
        diff_text,
        branches,
        commits,
    })
}

impl eframe::App for QletManageApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events(ctx);

        // Handle instant tray icon clicks and tray menu actions
        let mut tray_actions = Vec::new();
        if let Some(tray) = &self.tray {
            while let Ok(act) = tray.rx.try_recv() {
                tray_actions.push(act);
            }
        }
        for act in tray_actions {
            match act {
                TrayAction::Show => {
                    IS_HIDDEN.store(false, Ordering::SeqCst);
                    if let Some(tray) = &self.tray {
                        tray.toggle_item.set_text("Hide to Tray");
                    }
                    win32_set_window_visible(true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::Hide => {
                    IS_HIDDEN.store(true, Ordering::SeqCst);
                    if let Some(tray) = &self.tray {
                        tray.toggle_item.set_text("Show QletManage");
                    }
                    win32_set_window_visible(false);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
                TrayAction::OpenNav(section) => {
                    IS_HIDDEN.store(false, Ordering::SeqCst);
                    if let Some(tray) = &self.tray {
                        tray.toggle_item.set_text("Hide to Tray");
                    }
                    self.state.active_nav = section;
                    win32_set_window_visible(true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::SyncRepos => {
                    IS_HIDDEN.store(false, Ordering::SeqCst);
                    if let Some(tray) = &self.tray {
                        tray.toggle_item.set_text("Hide to Tray");
                    }
                    self.handle_action(UiAction::RefreshRepositories, ctx);
                    win32_set_window_visible(true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::CheckUpdates => {
                    IS_HIDDEN.store(false, Ordering::SeqCst);
                    if let Some(tray) = &self.tray {
                        tray.toggle_item.set_text("Hide to Tray");
                    }
                    self.state.active_nav = NavSection::Settings;
                    self.handle_action(UiAction::CheckForUpdates, ctx);
                    win32_set_window_visible(true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::Quit => {
                    QUITTING.store(true, Ordering::SeqCst);
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        // Hide to system tray on close when minimize_to_tray is enabled
        if !self.quitting
            && !QUITTING.load(Ordering::SeqCst)
            && self.state.settings.minimize_to_tray
            && self.tray.is_some()
            && ctx.input(|i| i.viewport().close_requested())
        {
            IS_HIDDEN.store(true, Ordering::SeqCst);
            if let Some(tray) = &self.tray {
                tray.toggle_item.set_text("Show QletManage");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            win32_set_window_visible(false);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        let actions = render_app(ctx, &mut self.state);
        for act in actions {
            self.handle_action(act, ctx);
        }

        // Real-time background refresh for local Git repo (every 2.5s when viewing Git screens)
        if matches!(
            self.state.active_nav,
            NavSection::GitChanges | NavSection::BranchesHistory
        ) && self.last_git_poll.elapsed() >= std::time::Duration::from_millis(2500)
        {
            self.last_git_poll = std::time::Instant::now();
            if let Some(repo) = self.state.active_git_repo_path.clone() {
                let staged = self.state.git_diff_staged;
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    if let Ok(ev) = load_git_bundle(&repo, staged) {
                        let _ = tx.send(ev);
                    }
                });
            }
        }

        // Real-time background sync for GitHub repositories (every 30s when online)
        if self.state.connection_state == ConnectionState::Online
            && !self.state.repos_loading
            && self.last_repo_poll.elapsed() >= std::time::Duration::from_secs(30)
        {
            self.last_repo_poll = std::time::Instant::now();
            self.dispatch_refresh_repos();
        }

        if self.state.repos_loading
            || self.state.upload_busy
            || self.state.security_busy
            || self.state.git_busy
            || self.state.connection_state == ConnectionState::Authenticating
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        } else if matches!(
            self.state.active_nav,
            NavSection::GitChanges | NavSection::BranchesHistory
        ) {
            ctx.request_repaint_after(std::time::Duration::from_millis(1200));
        }
    }
}

fn load_logo_rgba() -> Option<(Vec<u8>, u32, u32)> {
    let bytes = include_bytes!("../../../assets/icons/qletmanage-64.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt().with_env_filter("info").init();

    let logo_rgba = load_logo_rgba();
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1140.0, 680.0])
        .with_min_inner_size([900.0, 600.0])
        .with_drag_and_drop(true);

    if let Some((rgba, w, h)) = &logo_rgba {
        viewport = viewport.with_icon(egui::IconData {
            rgba: rgba.clone(),
            width: *w,
            height: *h,
        });
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "QletManage",
        options,
        Box::new(move |cc| match QletManageApp::new() {
            Ok(mut app) => {
                if let Some((rgba, w, h)) = logo_rgba {
                    let color_img =
                        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                    app.state.logo_texture = Some(cc.egui_ctx.load_texture(
                        "qletmanage_logo",
                        color_img,
                        egui::TextureOptions::LINEAR,
                    ));

                    // Build system tray icon & dynamic menu with instant Win32 + egui wakeup
                    let menu = Menu::new();
                    let toggle_item = MenuItem::new("Hide to Tray", true, None);
                    let upload_item = MenuItem::new("Upload Center", true, None);
                    let security_item = MenuItem::new("Security Center", true, None);
                    let sync_item = MenuItem::new("Sync GitHub Repositories", true, None);
                    let update_item = MenuItem::new("Check for Updates", true, None);
                    let settings_item = MenuItem::new("Settings", true, None);
                    let quit_item = MenuItem::new("Quit QletManage", true, None);

                    let toggle_id = toggle_item.id().clone();
                    let upload_id = upload_item.id().clone();
                    let security_id = security_item.id().clone();
                    let sync_id = sync_item.id().clone();
                    let update_id = update_item.id().clone();
                    let settings_id = settings_item.id().clone();
                    let quit_id = quit_item.id().clone();

                    let _ = menu.append(&toggle_item);
                    let _ = menu.append(&PredefinedMenuItem::separator());
                    let _ = menu.append(&upload_item);
                    let _ = menu.append(&security_item);
                    let _ = menu.append(&sync_item);
                    let _ = menu.append(&update_item);
                    let _ = menu.append(&settings_item);
                    let _ = menu.append(&PredefinedMenuItem::separator());
                    let _ = menu.append(&quit_item);

                    let (tray_tx, tray_rx) = mpsc::channel();
                    let click_tx = tray_tx.clone();
                    let click_ctx = cc.egui_ctx.clone();
                    TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = ev
                        {
                            IS_HIDDEN.store(false, Ordering::SeqCst);
                            win32_set_window_visible(true);
                            let _ = click_tx.send(TrayAction::Show);
                            click_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                            click_ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                            click_ctx.request_repaint();
                        }
                    }));

                    let menu_tx = tray_tx;
                    let menu_ctx = cc.egui_ctx.clone();
                    MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
                        let action = if ev.id == toggle_id {
                            if IS_HIDDEN.load(Ordering::SeqCst) {
                                Some(TrayAction::Show)
                            } else {
                                Some(TrayAction::Hide)
                            }
                        } else if ev.id == upload_id {
                            Some(TrayAction::OpenNav(NavSection::UploadCenter))
                        } else if ev.id == security_id {
                            Some(TrayAction::OpenNav(NavSection::SecurityCenter))
                        } else if ev.id == sync_id {
                            Some(TrayAction::SyncRepos)
                        } else if ev.id == update_id {
                            Some(TrayAction::CheckUpdates)
                        } else if ev.id == settings_id {
                            Some(TrayAction::OpenNav(NavSection::Settings))
                        } else if ev.id == quit_id {
                            Some(TrayAction::Quit)
                        } else {
                            None
                        };

                        if let Some(act) = action {
                            match act {
                                TrayAction::Hide => {
                                    IS_HIDDEN.store(true, Ordering::SeqCst);
                                    let _ = menu_tx.send(TrayAction::Hide);
                                    menu_ctx.request_repaint();
                                }
                                TrayAction::Quit => {
                                    QUITTING.store(true, Ordering::SeqCst);
                                    let _ = menu_tx.send(TrayAction::Quit);
                                    win32_set_window_visible(true);
                                    menu_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                                    menu_ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    menu_ctx.request_repaint();
                                }
                                other => {
                                    IS_HIDDEN.store(false, Ordering::SeqCst);
                                    win32_set_window_visible(true);
                                    let _ = menu_tx.send(other);
                                    menu_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                                    menu_ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                                    menu_ctx.request_repaint();
                                }
                            }
                        }
                    }));

                    if let Ok(icon) = TrayIconImage::from_rgba(rgba, w, h) {
                        if let Ok(tray) = TrayIconBuilder::new()
                            .with_menu(Box::new(menu))
                            .with_tooltip("QletManage — GitHub & Git Workspace")
                            .with_icon(icon)
                            .build()
                        {
                            app.tray = Some(TrayState {
                                _tray: tray,
                                toggle_item,
                                rx: tray_rx,
                            });
                        }
                    }
                }
                Ok(Box::new(app))
            }
            Err(e) => Err(format!("Failed to initialize QletManage: {e}").into()),
        }),
    )
}
