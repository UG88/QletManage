use chrono::{DateTime, Utc};
use qletmanage_core::{
    BranchInfo, CommitInfo, CreateRepoRequest, GitHubAccount, QletError, RepoVisibility,
    RepositorySummary, Result,
};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, USER_AGENT};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};

#[derive(Clone)]
pub struct GitHubClient {
    http: Client,
    base_url: String,
    token: String,
}

#[derive(Debug, Deserialize)]
struct GhUser {
    id: u64,
    login: String,
    name: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GhOwner {
    login: String,
}

#[derive(Debug, Deserialize)]
struct GhRepo {
    id: u64,
    name: String,
    full_name: String,
    owner: GhOwner,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    private: bool,
    #[serde(default)]
    visibility: Option<String>,
    #[serde(default)]
    default_branch: Option<String>,
    html_url: String,
    clone_url: String,
    #[serde(default)]
    ssh_url: String,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    stargazers_count: u64,
    #[serde(default)]
    forks_count: u64,
    #[serde(default)]
    open_issues_count: u64,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    updated_at: Option<DateTime<Utc>>,
    #[serde(default)]
    archived: bool,
}

#[derive(Debug, Deserialize)]
struct GhBranch {
    name: String,
    commit: GhBranchCommit,
}

#[derive(Debug, Deserialize)]
struct GhBranchCommit {
    sha: String,
}

#[derive(Debug, Deserialize)]
struct GhCommitItem {
    sha: String,
    commit: GhCommitDetail,
}

#[derive(Debug, Deserialize)]
struct GhCommitDetail {
    message: String,
    author: GhCommitAuthor,
}

#[derive(Debug, Deserialize)]
struct GhCommitAuthor {
    name: String,
    email: String,
    date: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct GhOrg {
    pub login: String,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct GhWorkflowRun {
    pub id: u64,
    pub name: Option<String>,
    pub status: Option<String>,
    pub conclusion: Option<String>,
    pub html_url: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
struct GhWorkflowRunsResponse {
    workflow_runs: Vec<GhWorkflowRun>,
}

#[derive(Debug, Deserialize)]
pub struct GhRelease {
    pub id: u64,
    pub tag_name: String,
    pub name: Option<String>,
    pub html_url: String,
    pub published_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
struct CreateRepoPayload<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
    private: bool,
    auto_init: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    gitignore_template: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    license_template: Option<&'a str>,
}

#[derive(Debug, Serialize)]
struct UpdateRepoPayload<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    private: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
}

impl GitHubClient {
    pub fn new(token: impl Into<String>) -> Result<Self> {
        Self::with_base_url("https://api.github.com", token)
    }

    pub fn with_base_url(base_url: impl Into<String>, token: impl Into<String>) -> Result<Self> {
        let token = token.into();
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static("QletManage/0.1.0"));
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/vnd.github+json"),
        );
        if !token.trim().is_empty() {
            let auth_val = HeaderValue::from_str(&format!("Bearer {}", token.trim()))
                .map_err(|_| QletError::Auth("Invalid GitHub token format".to_string()))?;
            headers.insert(AUTHORIZATION, auth_val);
        }

        let http = Client::builder()
            .default_headers(headers)
            .build()
            .map_err(|e| QletError::Network(e.to_string()))?;

        Ok(Self {
            http,
            base_url: base_url.into().trim_end_matches('/').to_string(),
            token,
        })
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    async fn check_response(&self, resp: reqwest::Response) -> Result<reqwest::Response> {
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }
        let body = resp.text().await.unwrap_or_default();
        match status {
            StatusCode::UNAUTHORIZED => Err(QletError::Auth(
                "GitHub authentication failed (401 Unauthorized). Token may be expired or revoked — reconnect in Settings."
                    .to_string(),
            )),
            StatusCode::FORBIDDEN if body.to_lowercase().contains("rate limit") => Err(
                QletError::RateLimited("GitHub API rate limit exceeded".to_string()),
            ),
            StatusCode::FORBIDDEN => Err(QletError::Auth(format!(
                "Insufficient GitHub token permissions (403 Forbidden). Ensure your token has repository access (classic `repo` scope or Fine-grained Repository permissions): {body}"
            ))),
            StatusCode::TOO_MANY_REQUESTS => Err(QletError::RateLimited(
                "GitHub API rate limit exceeded (429)".to_string(),
            )),
            _ => Err(QletError::Network(format!(
                "GitHub API returned {status}: {body}"
            ))),
        }
    }

    pub async fn verify_account(&self) -> Result<GitHubAccount> {
        let url = format!("{}/user", self.base_url);
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;

        let scopes = resp
            .headers()
            .get("x-oauth-scopes")
            .and_then(|v| v.to_str().ok())
            .map(|s| {
                s.split(',')
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        let resp = self.check_response(resp).await?;
        let user: GhUser = resp
            .json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;

        Ok(GitHubAccount {
            id: user.id.to_string(),
            username: user.login,
            display_name: user.name,
            avatar_url: user.avatar_url,
            api_base_url: self.base_url.clone(),
            scopes,
            is_active: true,
            added_at: Utc::now(),
        })
    }

    pub async fn list_repositories(&self, per_page: usize) -> Result<Vec<RepositorySummary>> {
        let url = format!(
            "{}/user/repos?affiliation=owner,collaborator,organization_member&sort=updated&per_page={}",
            self.base_url,
            per_page.clamp(1, 100)
        );
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        let repos: Vec<GhRepo> = resp
            .json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        Ok(repos.into_iter().map(Into::into).collect())
    }

    pub async fn list_orgs(&self) -> Result<Vec<GhOrg>> {
        let url = format!("{}/user/orgs", self.base_url);
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        resp.json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))
    }

    pub async fn search_public_repositories(
        &self,
        query: &str,
        per_page: usize,
    ) -> Result<Vec<RepositorySummary>> {
        #[derive(Deserialize)]
        struct GhSearchReposResponse {
            #[serde(default)]
            items: Vec<GhRepo>,
        }
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let encoded: String = q
            .bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    (b as char).to_string()
                }
                b' ' => "+".to_string(),
                _ => format!("%{:02X}", b),
            })
            .collect();
        let url = format!(
            "{}/search/repositories?q={}&sort=stars&order=desc&per_page={}",
            self.base_url,
            encoded,
            per_page.clamp(1, 50)
        );
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        let parsed: GhSearchReposResponse = resp
            .json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        Ok(parsed.items.into_iter().map(Into::into).collect())
    }

    pub async fn create_repository(&self, req: &CreateRepoRequest) -> Result<RepositorySummary> {
        let url = match req
            .owner
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(org) => format!("{}/orgs/{org}/repos", self.base_url),
            None => format!("{}/user/repos", self.base_url),
        };
        let payload = CreateRepoPayload {
            name: &req.name,
            description: req.description.as_deref(),
            private: req.private,
            auto_init: req.auto_init,
            gitignore_template: req.gitignore_template.as_deref(),
            license_template: req.license_template.as_deref(),
        };
        let resp = self
            .http
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        let repo: GhRepo = resp
            .json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        Ok(repo.into())
    }

    fn validate_segment(seg: &str) -> Result<&str> {
        let s = seg.trim();
        if s.is_empty()
            || s == "."
            || s == ".."
            || s.contains('/')
            || s.contains('\\')
            || s.contains('?')
            || s.contains('#')
            || s.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(QletError::Validation(format!(
                "Invalid GitHub identifier: '{seg}'"
            )));
        }
        Ok(s)
    }

    pub async fn list_branches(&self, owner: &str, repo: &str) -> Result<Vec<BranchInfo>> {
        let owner = Self::validate_segment(owner)?;
        let repo = Self::validate_segment(repo)?;
        let url = format!(
            "{}/repos/{owner}/{repo}/branches?per_page=100",
            self.base_url
        );
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        let branches: Vec<GhBranch> = resp
            .json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        Ok(branches
            .into_iter()
            .map(|b| BranchInfo {
                name: b.name,
                commit_sha: b.commit.sha,
                is_head: false,
                is_remote: true,
                ahead: 0,
                behind: 0,
            })
            .collect())
    }

    pub async fn verify_remote_commit(
        &self,
        owner: &str,
        repo: &str,
        sha: &str,
    ) -> Result<CommitInfo> {
        let url = format!("{}/repos/{owner}/{repo}/commits/{sha}", self.base_url);
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        let item: GhCommitItem = resp
            .json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let short_sha = item.sha.chars().take(7).collect();
        Ok(CommitInfo {
            sha: item.sha,
            short_sha,
            message: item.commit.message,
            author_name: item.commit.author.name,
            author_email: item.commit.author.email,
            timestamp: item.commit.author.date,
        })
    }

    pub async fn list_workflow_runs(&self, owner: &str, repo: &str) -> Result<Vec<GhWorkflowRun>> {
        let owner = Self::validate_segment(owner)?;
        let repo = Self::validate_segment(repo)?;
        let url = format!(
            "{}/repos/{owner}/{repo}/actions/runs?per_page=10",
            self.base_url
        );
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        let data: GhWorkflowRunsResponse = resp
            .json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        Ok(data.workflow_runs)
    }

    pub async fn list_releases(&self, owner: &str, repo: &str) -> Result<Vec<GhRelease>> {
        let owner = Self::validate_segment(owner)?;
        let repo = Self::validate_segment(repo)?;
        let url = format!(
            "{}/repos/{owner}/{repo}/releases?per_page=10",
            self.base_url
        );
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        resp.json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))
    }

    pub async fn update_repository(
        &self,
        owner: &str,
        repo: &str,
        new_name: Option<&str>,
        private: Option<bool>,
        description: Option<&str>,
    ) -> Result<RepositorySummary> {
        let owner = Self::validate_segment(owner)?;
        let repo = Self::validate_segment(repo)?;
        let url = format!("{}/repos/{owner}/{repo}", self.base_url);
        let payload = UpdateRepoPayload {
            name: new_name,
            private,
            description,
        };
        let resp = self
            .http
            .patch(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        let updated: GhRepo = resp
            .json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        Ok(updated.into())
    }

    pub async fn delete_repository(&self, owner: &str, repo: &str) -> Result<()> {
        let owner = Self::validate_segment(owner)?;
        let repo = Self::validate_segment(repo)?;
        let url = format!("{}/repos/{owner}/{repo}", self.base_url);
        let resp = self
            .http
            .delete(&url)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        self.check_response(resp).await?;
        Ok(())
    }

    fn validate_repo_path(path: &str) -> Result<String> {
        let cleaned = path.trim().trim_matches('/');
        if cleaned.is_empty() {
            return Ok(String::new());
        }
        for part in cleaned.split('/') {
            if part.is_empty()
                || part == "."
                || part == ".."
                || part.contains('\\')
                || part.contains('?')
                || part.contains('#')
                || part.chars().any(|c| c.is_control())
            {
                return Err(QletError::Validation(format!(
                    "Invalid repository path: '{path}'"
                )));
            }
        }
        Ok(cleaned.to_string())
    }

    pub async fn get_user_profile(&self) -> Result<GhUserProfile> {
        let url = format!("{}/user", self.base_url);
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        resp.json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))
    }

    pub async fn update_user_profile(
        &self,
        name: Option<&str>,
        bio: Option<&str>,
        company: Option<&str>,
        location: Option<&str>,
        blog: Option<&str>,
    ) -> Result<GhUserProfile> {
        #[derive(Serialize)]
        struct ProfilePatch<'a> {
            #[serde(skip_serializing_if = "Option::is_none")]
            name: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            bio: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            company: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            location: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            blog: Option<&'a str>,
        }
        let url = format!("{}/user", self.base_url);
        let payload = ProfilePatch {
            name,
            bio,
            company,
            location,
            blog,
        };
        let resp = self
            .http
            .patch(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        resp.json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))
    }

    pub async fn list_repo_contents(
        &self,
        owner: &str,
        repo: &str,
        path: &str,
        branch: &str,
    ) -> Result<Vec<GhContentEntry>> {
        let owner = Self::validate_segment(owner)?;
        let repo = Self::validate_segment(repo)?;
        let rel = Self::validate_repo_path(path)?;
        let branch = Self::validate_segment(branch)?;
        let url = if rel.is_empty() {
            format!("{}/repos/{owner}/{repo}/contents?ref={branch}", self.base_url)
        } else {
            format!(
                "{}/repos/{owner}/{repo}/contents/{rel}?ref={branch}",
                self.base_url
            )
        };
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        let mut entries: Vec<GhContentEntry> = resp
            .json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        entries.sort_by(|a, b| {
            let a_dir = a.kind == "dir";
            let b_dir = b.kind == "dir";
            b_dir.cmp(&a_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(entries)
    }

    pub async fn get_repo_file(
        &self,
        owner: &str,
        repo: &str,
        path: &str,
        branch: &str,
    ) -> Result<(String, String)> {
        #[derive(Deserialize)]
        struct GhFileBlob {
            sha: String,
            #[serde(default)]
            content: String,
            #[serde(default)]
            encoding: String,
        }
        let owner = Self::validate_segment(owner)?;
        let repo = Self::validate_segment(repo)?;
        let rel = Self::validate_repo_path(path)?;
        if rel.is_empty() {
            return Err(QletError::Validation("File path cannot be empty".into()));
        }
        let branch = Self::validate_segment(branch)?;
        let url = format!(
            "{}/repos/{owner}/{repo}/contents/{rel}?ref={branch}",
            self.base_url
        );
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        let blob: GhFileBlob = resp
            .json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        if blob.encoding != "base64" {
            return Err(QletError::Network(format!(
                "Unsupported GitHub file encoding: {}",
                blob.encoding
            )));
        }
        let bytes = b64_decode(&blob.content)?;
        let text = String::from_utf8(bytes)
            .map_err(|_| QletError::Validation("Binary or non-UTF-8 file cannot be edited as text".into()))?;
        Ok((text, blob.sha))
    }

    pub async fn put_repo_file(
        &self,
        owner: &str,
        repo: &str,
        path: &str,
        branch: &str,
        message: &str,
        content: &str,
        sha: Option<&str>,
    ) -> Result<String> {
        #[derive(Serialize)]
        struct PutFilePayload<'a> {
            message: &'a str,
            content: String,
            branch: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            sha: Option<&'a str>,
        }
        #[derive(Deserialize)]
        struct PutFileResp {
            commit: PutCommit,
        }
        #[derive(Deserialize)]
        struct PutCommit {
            sha: String,
        }
        let owner = Self::validate_segment(owner)?;
        let repo = Self::validate_segment(repo)?;
        let rel = Self::validate_repo_path(path)?;
        if rel.is_empty() {
            return Err(QletError::Validation("File path cannot be empty".into()));
        }
        let branch = Self::validate_segment(branch)?;
        let msg = if message.trim().is_empty() {
            format!("Update {rel} via QletManage")
        } else {
            message.trim().to_string()
        };
        let url = format!("{}/repos/{owner}/{repo}/contents/{rel}", self.base_url);
        let payload = PutFilePayload {
            message: &msg,
            content: b64_encode(content.as_bytes()),
            branch,
            sha,
        };
        let resp = self
            .http
            .put(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        let parsed: PutFileResp = resp
            .json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        Ok(parsed.commit.sha)
    }

    pub async fn delete_repo_file(
        &self,
        owner: &str,
        repo: &str,
        path: &str,
        branch: &str,
        message: &str,
        sha: &str,
    ) -> Result<String> {
        #[derive(Serialize)]
        struct DelFilePayload<'a> {
            message: &'a str,
            sha: &'a str,
            branch: &'a str,
        }
        #[derive(Deserialize)]
        struct DelFileResp {
            commit: DelCommit,
        }
        #[derive(Deserialize)]
        struct DelCommit {
            sha: String,
        }
        let owner = Self::validate_segment(owner)?;
        let repo = Self::validate_segment(repo)?;
        let rel = Self::validate_repo_path(path)?;
        if rel.is_empty() {
            return Err(QletError::Validation("File path cannot be empty".into()));
        }
        let branch = Self::validate_segment(branch)?;
        let msg = if message.trim().is_empty() {
            format!("Delete {rel} via QletManage")
        } else {
            message.trim().to_string()
        };
        let url = format!("{}/repos/{owner}/{repo}/contents/{rel}", self.base_url);
        let payload = DelFilePayload {
            message: &msg,
            sha,
            branch,
        };
        let resp = self
            .http
            .delete(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        let resp = self.check_response(resp).await?;
        let parsed: DelFileResp = resp
            .json()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;
        Ok(parsed.commit.sha)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GhUserProfile {
    pub login: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub company: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub blog: Option<String>,
    #[serde(default)]
    pub public_repos: u64,
    #[serde(default)]
    pub owned_private_repos: Option<u64>,
    #[serde(default)]
    pub followers: u64,
    #[serde(default)]
    pub following: u64,
    #[serde(default)]
    pub html_url: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GhContentEntry {
    pub name: String,
    pub path: String,
    pub sha: String,
    #[serde(default)]
    pub size: u64,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub html_url: Option<String>,
}

fn b64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as usize as u8 as char } else { '=' });
    }
    out
}

fn b64_decode(input: &str) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        if b == b'\n' || b == b'\r' || b == b' ' || b == b'\t' {
            continue;
        }
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(QletError::Network("Invalid base64 character in GitHub file".into())),
        } as u32;
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

impl From<GhRepo> for RepositorySummary {
    fn from(r: GhRepo) -> Self {
        let visibility = match r.visibility.as_deref() {
            Some("internal") => RepoVisibility::Internal,
            Some("private") => RepoVisibility::Private,
            Some("public") => RepoVisibility::Public,
            _ => {
                if r.private {
                    RepoVisibility::Private
                } else {
                    RepoVisibility::Public
                }
            }
        };
        Self {
            id: r.id,
            name: r.name,
            full_name: r.full_name,
            owner: r.owner.login,
            description: r.description,
            visibility,
            default_branch: r.default_branch.unwrap_or_else(|| "main".to_string()),
            html_url: r.html_url,
            clone_url: r.clone_url,
            ssh_url: r.ssh_url,
            language: r.language,
            stargazers_count: r.stargazers_count,
            forks_count: r.forks_count,
            open_issues_count: r.open_issues_count,
            size_kb: r.size,
            updated_at: r.updated_at.unwrap_or_else(Utc::now),
            archived: r.archived,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseUpdateInfo {
    pub latest_tag: String,
    pub release_name: String,
    pub html_url: String,
    pub notes: String,
    pub update_available: bool,
}

#[derive(Debug, Deserialize)]
struct GhLatestRelease {
    tag_name: String,
    name: Option<String>,
    html_url: String,
    body: Option<String>,
}

pub fn is_newer_semver(latest_tag: &str, current_version: &str) -> bool {
    let parse = |s: &str| -> (u64, u64, u64) {
        let clean = s.trim().trim_start_matches(['v', 'V']);
        let core = clean.split('-').next().unwrap_or("");
        let mut parts = core.split('.');
        let maj = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        let min = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        let pat = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        (maj, min, pat)
    };
    parse(latest_tag) > parse(current_version)
}

/// Checks GitHub Releases (`GET /repos/{owner}/{repo}/releases/latest`) for a newer version.
pub async fn check_latest_release(
    base_url: &str,
    owner: &str,
    repo: &str,
    current_version: &str,
) -> Result<ReleaseUpdateInfo> {
    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_static("QletManage/0.1.0"));
    headers.insert(
        ACCEPT,
        HeaderValue::from_static("application/vnd.github+json"),
    );
    let http = Client::builder()
        .default_headers(headers)
        .build()
        .map_err(|e| QletError::Network(e.to_string()))?;

    let url = format!(
        "{}/repos/{owner}/{repo}/releases/latest",
        base_url.trim_end_matches('/')
    );
    let resp = http
        .get(&url)
        .send()
        .await
        .map_err(|e| QletError::Network(e.to_string()))?;

    if resp.status() == StatusCode::NOT_FOUND {
        return Ok(ReleaseUpdateInfo {
            latest_tag: format!("v{current_version}"),
            release_name: "No published GitHub release yet".to_string(),
            html_url: format!("https://github.com/{owner}/{repo}/releases"),
            notes: String::new(),
            update_available: false,
        });
    }
    if !resp.status().is_success() {
        return Err(QletError::Network(format!(
            "GitHub release check returned {}",
            resp.status()
        )));
    }
    let rel: GhLatestRelease = resp
        .json()
        .await
        .map_err(|e| QletError::Network(e.to_string()))?;
    let update_available = is_newer_semver(&rel.tag_name, current_version);
    Ok(ReleaseUpdateInfo {
        latest_tag: rel.tag_name.clone(),
        release_name: rel.name.unwrap_or(rel.tag_name),
        html_url: rel.html_url,
        notes: rel.body.unwrap_or_default(),
        update_available,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn verifies_account_and_lists_repos() {
        let server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/user"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("x-oauth-scopes", "repo, read:org")
                    .set_body_json(serde_json::json!({
                        "id": 42,
                        "login": "octo-dev",
                        "name": "Octo Dev",
                        "avatar_url": null
                    })),
            )
            .mount(&server)
            .await;

        Mock::given(method("GET"))
            .and(path("/user/repos"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                {
                    "id": 1001,
                    "name": "qlet-demo",
                    "full_name": "octo-dev/qlet-demo",
                    "owner": { "login": "octo-dev" },
                    "description": "Demo repo",
                    "private": true,
                    "visibility": "private",
                    "default_branch": "main",
                    "html_url": "https://github.com/octo-dev/qlet-demo",
                    "clone_url": "https://github.com/octo-dev/qlet-demo.git",
                    "ssh_url": "git@github.com:octo-dev/qlet-demo.git",
                    "language": "Rust",
                    "stargazers_count": 3,
                    "forks_count": 1,
                    "open_issues_count": 0,
                    "size": 120,
                    "updated_at": "2026-12-19T10:00:00Z",
                    "archived": false
                }
            ])))
            .mount(&server)
            .await;

        let client = GitHubClient::with_base_url(server.uri(), "ghp_test_token").unwrap();
        let acc = client.verify_account().await.unwrap();
        assert_eq!(acc.username, "octo-dev");
        assert_eq!(acc.scopes, vec!["repo", "read:org"]);

        let repos = client.list_repositories(30).await.unwrap();
        assert_eq!(repos.len(), 1);
        assert_eq!(repos[0].full_name, "octo-dev/qlet-demo");
        assert_eq!(repos[0].visibility, RepoVisibility::Private);
    }

    #[tokio::test]
    async fn handles_auth_errors_rate_limits_and_delete() {
        let server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/user"))
            .respond_with(ResponseTemplate::new(401))
            .mount(&server)
            .await;

        Mock::given(method("GET"))
            .and(path("/user/orgs"))
            .respond_with(ResponseTemplate::new(429))
            .mount(&server)
            .await;

        Mock::given(method("DELETE"))
            .and(path("/repos/octo-dev/qlet-demo"))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;

        let client = GitHubClient::with_base_url(server.uri(), "bad_token").unwrap();
        assert!(matches!(
            client.verify_account().await.unwrap_err(),
            QletError::Auth(_)
        ));
        assert!(matches!(
            client.list_orgs().await.unwrap_err(),
            QletError::RateLimited(_)
        ));
        client
            .delete_repository("octo-dev", "qlet-demo")
            .await
            .unwrap();
    }
}
