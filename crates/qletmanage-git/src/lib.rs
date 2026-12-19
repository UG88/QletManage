use chrono::{DateTime, TimeZone, Utc};
use qletmanage_core::{BranchInfo, CommitInfo, FileChangeKind, GitFileStatus, QletError, Result};
use std::path::Path;
use std::process::{Command, Output};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn git_cmd(cwd: Option<&Path>, token: Option<&str>) -> Command {
    let mut cmd = Command::new("git");
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    cmd.env("GCM_INTERACTIVE", "never");

    if let Some(tok) = token {
        if !tok.is_empty() {
            // Configure HTTPS credential rewrite in-memory via env vars (never written to disk)
            cmd.env("GIT_CONFIG_COUNT", "1");
            cmd.env(
                "GIT_CONFIG_KEY_0",
                format!("url.https://x-access-token:{tok}@github.com/.insteadOf"),
            );
            cmd.env("GIT_CONFIG_VALUE_0", "https://github.com/");
        }
    }

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    cmd
}

fn sanitize_err(msg: &str, token: Option<&str>) -> String {
    match token {
        Some(tok) if !tok.is_empty() => msg.replace(tok, "[REDACTED]"),
        _ => msg.to_string(),
    }
}

fn run_git_output(cwd: Option<&Path>, args: &[&str], token: Option<&str>) -> Result<Output> {
    let output = git_cmd(cwd, token)
        .args(args)
        .output()
        .map_err(|e| QletError::Git(format!("Failed to invoke git CLI: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if !stderr.trim().is_empty() {
            stderr.trim()
        } else if !stdout.trim().is_empty() {
            stdout.trim()
        } else {
            "git command failed"
        };
        return Err(QletError::Git(sanitize_err(detail, token)));
    }

    Ok(output)
}

fn run_git_stdout(cwd: &Path, args: &[&str], token: Option<&str>) -> Result<String> {
    let output = run_git_output(Some(cwd), args, token)?;
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn git_succeeds(cwd: &Path, args: &[&str]) -> bool {
    git_cmd(Some(cwd), None)
        .args(args)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn init_repo(path: &Path, initial_branch: Option<&str>) -> Result<()> {
    std::fs::create_dir_all(path)?;
    let mut args = vec!["init"];
    if let Some(branch) = initial_branch {
        args.push("-b");
        args.push(branch);
    }
    run_git_output(Some(path), &args, None)?;
    Ok(())
}

pub fn clone_repo(url: &str, dest: &Path, token: Option<&str>) -> Result<()> {
    let dest_str = dest.to_string_lossy();
    run_git_output(None, &["clone", url, dest_str.as_ref()], token)?;
    Ok(())
}

pub fn ensure_remote(repo_path: &Path, name: &str, url: &str) -> Result<()> {
    if git_succeeds(repo_path, &["remote", "get-url", name]) {
        run_git_output(Some(repo_path), &["remote", "set-url", name, url], None)?;
    } else {
        run_git_output(Some(repo_path), &["remote", "add", name, url], None)?;
    }
    Ok(())
}

fn kind_from_code(c: u8) -> Option<FileChangeKind> {
    match c {
        b'A' => Some(FileChangeKind::Added),
        b'M' | b'T' => Some(FileChangeKind::Modified),
        b'D' => Some(FileChangeKind::Deleted),
        b'R' | b'C' => Some(FileChangeKind::Renamed),
        _ => None,
    }
}

pub fn status(repo_path: &Path) -> Result<Vec<GitFileStatus>> {
    let output = run_git_output(
        Some(repo_path),
        &["status", "--porcelain=v1", "-z", "-uall"],
        None,
    )?;
    let raw = &output.stdout;
    let mut out = Vec::new();
    let mut i = 0;

    while i < raw.len() {
        let Some(rel_nul) = raw[i..].iter().position(|&b| b == 0) else {
            break;
        };
        let entry = &raw[i..i + rel_nul];
        i += rel_nul + 1;

        if entry.len() < 4 {
            continue;
        }
        let x = entry[0];
        let y = entry[1];
        let path = String::from_utf8_lossy(&entry[3..]).to_string();

        // With `-z`, rename/copy entries emit an extra NUL-terminated source path right after.
        if matches!(x, b'R' | b'C') || matches!(y, b'R' | b'C') {
            if let Some(orig_nul) = raw[i..].iter().position(|&b| b == 0) {
                i += orig_nul + 1;
            }
        }

        let conflicted = x == b'U'
            || y == b'U'
            || (x == b'A' && y == b'A')
            || (x == b'D' && y == b'D');
        if conflicted {
            out.push(GitFileStatus {
                path,
                staged: false,
                kind: FileChangeKind::Conflicted,
            });
            continue;
        }

        if x == b'?' && y == b'?' {
            out.push(GitFileStatus {
                path,
                staged: false,
                kind: FileChangeKind::Untracked,
            });
            continue;
        }

        if let Some(kind) = kind_from_code(x) {
            out.push(GitFileStatus {
                path: path.clone(),
                staged: true,
                kind,
            });
        }

        if let Some(kind) = kind_from_code(y) {
            out.push(GitFileStatus {
                path,
                staged: false,
                kind,
            });
        }
    }

    Ok(out)
}

pub fn stage_all(repo_path: &Path) -> Result<()> {
    run_git_output(Some(repo_path), &["add", "-A"], None)?;
    Ok(())
}

pub fn stage_file(repo_path: &Path, rel_path: &str) -> Result<()> {
    run_git_output(Some(repo_path), &["add", "-A", "--", rel_path], None)?;
    Ok(())
}

pub fn unstage_file(repo_path: &Path, rel_path: &str) -> Result<()> {
    if git_succeeds(repo_path, &["rev-parse", "--verify", "--quiet", "HEAD"]) {
        run_git_output(Some(repo_path), &["reset", "-q", "HEAD", "--", rel_path], None)?;
    } else {
        run_git_output(Some(repo_path), &["rm", "--cached", "-q", "--", rel_path], None)?;
    }
    Ok(())
}

pub fn diff_text(repo_path: &Path, staged: bool) -> Result<String> {
    let args: &[&str] = if staged {
        &["diff", "--cached", "--no-color"]
    } else {
        &["diff", "--no-color"]
    };
    run_git_stdout(repo_path, args, None)
}

pub fn commit(
    repo_path: &Path,
    message: &str,
    author_name: &str,
    author_email: &str,
) -> Result<String> {
    if message.trim().is_empty() {
        return Err(QletError::Validation(
            "Commit message cannot be empty".to_string(),
        ));
    }

    let name_cfg = format!("user.name={author_name}");
    let email_cfg = format!("user.email={author_email}");
    run_git_output(
        Some(repo_path),
        &["-c", &name_cfg, "-c", &email_cfg, "commit", "-m", message],
        None,
    )?;

    let sha = run_git_stdout(repo_path, &["rev-parse", "HEAD"], None)?;
    Ok(sha.trim().to_string())
}

pub fn list_branches(repo_path: &Path) -> Result<Vec<BranchInfo>> {
    let stdout = run_git_stdout(
        repo_path,
        &[
            "for-each-ref",
            "--format=%(HEAD)\t%(refname)\t%(refname:short)\t%(objectname)\t%(symref)",
            "refs/heads",
            "refs/remotes",
        ],
        None,
    )?;

    let mut out = Vec::new();
    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 4 {
            continue;
        }
        let symref = parts.get(4).copied().unwrap_or("");
        if !symref.is_empty() {
            continue;
        }

        let is_head = parts[0].trim() == "*";
        let full_ref = parts[1];
        let name = parts[2].to_string();
        let commit_sha = parts[3].trim().to_string();
        let is_remote = full_ref.starts_with("refs/remotes/");

        out.push(BranchInfo {
            name,
            commit_sha,
            is_head,
            is_remote,
            ahead: 0,
            behind: 0,
        });
    }

    Ok(out)
}

pub fn create_and_checkout_branch(repo_path: &Path, branch_name: &str) -> Result<()> {
    run_git_output(Some(repo_path), &["checkout", "-b", branch_name], None)?;
    Ok(())
}

pub fn checkout_branch(repo_path: &Path, branch_name: &str) -> Result<()> {
    run_git_output(Some(repo_path), &["checkout", branch_name], None)?;
    Ok(())
}

pub fn ensure_branch_checked_out(repo_path: &Path, branch_name: &str) -> Result<()> {
    let refname = format!("refs/heads/{branch_name}");
    if git_succeeds(repo_path, &["show-ref", "--verify", "--quiet", &refname]) {
        return checkout_branch(repo_path, branch_name);
    }
    if git_succeeds(repo_path, &["rev-parse", "--verify", "--quiet", "HEAD"]) {
        return create_and_checkout_branch(repo_path, branch_name);
    }
    run_git_output(Some(repo_path), &["symbolic-ref", "HEAD", &refname], None)?;
    Ok(())
}

pub fn list_commits(repo_path: &Path, limit: usize) -> Result<Vec<CommitInfo>> {
    if !git_succeeds(repo_path, &["rev-parse", "--verify", "--quiet", "HEAD"]) {
        return Ok(Vec::new());
    }

    let limit_str = limit.max(1).to_string();
    let stdout = run_git_stdout(
        repo_path,
        &[
            "log",
            "-n",
            &limit_str,
            "--format=%H%x1f%h%x1f%an%x1f%ae%x1f%ct%x1f%B%x1e",
        ],
        None,
    )?;

    let mut out = Vec::new();
    for record in stdout.split('\x1e') {
        let record = record.trim_matches(|c| c == '\r' || c == '\n');
        if record.is_empty() {
            continue;
        }
        let fields: Vec<&str> = record.splitn(6, '\x1f').collect();
        if fields.len() < 6 {
            continue;
        }
        let ts_secs = fields[4].trim().parse::<i64>().unwrap_or(0);
        let timestamp: DateTime<Utc> = Utc
            .timestamp_opt(ts_secs, 0)
            .single()
            .unwrap_or_else(Utc::now);

        out.push(CommitInfo {
            sha: fields[0].trim().to_string(),
            short_sha: fields[1].trim().to_string(),
            author_name: fields[2].trim().to_string(),
            author_email: fields[3].trim().to_string(),
            timestamp,
            message: fields[5].trim().to_string(),
        });
    }

    Ok(out)
}

pub fn fetch_remote(repo_path: &Path, remote_name: &str, token: Option<&str>) -> Result<()> {
    run_git_output(Some(repo_path), &["fetch", remote_name], token)?;
    Ok(())
}

pub fn pull_fast_forward(
    repo_path: &Path,
    remote_name: &str,
    branch_name: &str,
    token: Option<&str>,
) -> Result<()> {
    run_git_output(
        Some(repo_path),
        &["pull", "--ff-only", remote_name, branch_name],
        token,
    )?;
    Ok(())
}

pub fn push_branch(
    repo_path: &Path,
    remote_name: &str,
    branch_name: &str,
    token: Option<&str>,
) -> Result<()> {
    let refspec = format!("refs/heads/{branch_name}:refs/heads/{branch_name}");
    run_git_output(Some(repo_path), &["push", remote_name, &refspec], token)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn init_commit_branch_and_push_to_bare_remote() {
        let remote_dir = TempDir::new().expect("remote dir");
        run_git_output(Some(remote_dir.path()), &["init", "--bare"], None).expect("init bare");

        let work_dir = TempDir::new().expect("work dir");
        init_repo(work_dir.path(), Some("main")).expect("init repo");
        ensure_remote(
            work_dir.path(),
            "origin",
            remote_dir.path().to_str().unwrap(),
        )
        .expect("set remote");

        std::fs::write(work_dir.path().join("README.md"), "# QletManage\n").unwrap();
        let st = status(work_dir.path()).expect("status");
        assert_eq!(st.len(), 1);
        assert!(!st[0].staged);

        stage_all(work_dir.path()).expect("stage all");
        let sha =
            commit(work_dir.path(), "Initial commit", "Dev", "dev@example.com").expect("commit");
        assert!(sha.len() >= 40);

        push_branch(work_dir.path(), "origin", "main", None).expect("push");

        let commits = list_commits(work_dir.path(), 10).expect("commits");
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].message, "Initial commit");

        create_and_checkout_branch(work_dir.path(), "feature/ui").expect("branch");
        let branches = list_branches(work_dir.path()).expect("branches");
        assert!(branches.iter().any(|b| b.name == "feature/ui" && b.is_head));

        let err = commit(work_dir.path(), "   ", "Dev", "dev@example.com").expect_err("empty msg");
        assert!(matches!(err, QletError::Validation(_)));

        std::fs::remove_file(work_dir.path().join("README.md")).unwrap();
        stage_all(work_dir.path()).expect("stage deletion");
        let st = status(work_dir.path()).expect("status");
        assert!(st
            .iter()
            .any(|s| s.path == "README.md" && s.staged && s.kind == FileChangeKind::Deleted));

        ensure_branch_checked_out(work_dir.path(), "release/v1").expect("ensure branch");
        let branches = list_branches(work_dir.path()).expect("branches");
        assert!(branches.iter().any(|b| b.name == "release/v1" && b.is_head));
    }

    #[test]
    fn supports_sha256_repositories() {
        let work_dir = TempDir::new().expect("sha256 work dir");
        run_git_output(
            Some(work_dir.path()),
            &["init", "--object-format=sha256", "-b", "main"],
            None,
        )
        .expect("init sha256 repo");

        std::fs::write(work_dir.path().join("hello.txt"), "sha256 world\n").unwrap();
        let st = status(work_dir.path()).expect("sha256 status");
        assert_eq!(st.len(), 1);
        assert_eq!(st[0].kind, FileChangeKind::Untracked);

        stage_all(work_dir.path()).expect("sha256 stage");
        let sha = commit(work_dir.path(), "SHA-256 commit", "Dev", "dev@example.com")
            .expect("sha256 commit");
        assert_eq!(sha.len(), 64);

        let commits = list_commits(work_dir.path(), 5).expect("sha256 commits");
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].message, "SHA-256 commit");

        let branches = list_branches(work_dir.path()).expect("sha256 branches");
        assert!(branches.iter().any(|b| b.name == "main" && b.is_head));
    }
}
