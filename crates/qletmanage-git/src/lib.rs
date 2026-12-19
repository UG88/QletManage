use chrono::{DateTime, TimeZone, Utc};
use git2::{
    BranchType, Cred, DiffOptions, FetchOptions, IndexAddOption, PushOptions, RemoteCallbacks,
    Repository, Signature, StatusOptions,
};
use qletmanage_core::{BranchInfo, CommitInfo, FileChangeKind, GitFileStatus, QletError, Result};
use std::path::Path;

fn map_git_err(e: git2::Error) -> QletError {
    QletError::Git(e.message().to_string())
}

fn make_callbacks<'a>(token: Option<&'a str>) -> RemoteCallbacks<'a> {
    let mut callbacks = RemoteCallbacks::new();
    if let Some(tok) = token {
        let tok_owned = tok.to_string();
        callbacks.credentials(move |_url, username_from_url, _allowed_types| {
            let user = username_from_url.unwrap_or("x-access-token");
            Cred::userpass_plaintext(user, &tok_owned)
        });
    }
    callbacks
}

pub fn init_repo(path: &Path, initial_branch: Option<&str>) -> Result<()> {
    let mut opts = git2::RepositoryInitOptions::new();
    if let Some(branch) = initial_branch {
        opts.initial_head(branch);
    }
    Repository::init_opts(path, &opts).map_err(map_git_err)?;
    Ok(())
}

pub fn clone_repo(url: &str, dest: &Path, token: Option<&str>) -> Result<()> {
    let callbacks = make_callbacks(token);
    let mut fetch_opts = FetchOptions::new();
    fetch_opts.remote_callbacks(callbacks);

    let mut builder = git2::build::RepoBuilder::new();
    builder.fetch_options(fetch_opts);
    builder.clone(url, dest).map_err(map_git_err)?;
    Ok(())
}

pub fn ensure_remote(repo_path: &Path, name: &str, url: &str) -> Result<()> {
    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    if repo.find_remote(name).is_ok() {
        repo.remote_set_url(name, url).map_err(map_git_err)?;
    } else {
        repo.remote(name, url).map_err(map_git_err)?;
    }
    Ok(())
}

pub fn status(repo_path: &Path) -> Result<Vec<GitFileStatus>> {
    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    let mut opts = StatusOptions::new();
    opts.include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false);

    let statuses = repo.statuses(Some(&mut opts)).map_err(map_git_err)?;
    let mut out = Vec::new();

    for entry in statuses.iter() {
        let path = entry.path().unwrap_or("").to_string();
        let st = entry.status();

        if st.is_conflicted() {
            out.push(GitFileStatus {
                path,
                staged: false,
                kind: FileChangeKind::Conflicted,
            });
            continue;
        }

        if st.is_index_new() {
            out.push(GitFileStatus {
                path: path.clone(),
                staged: true,
                kind: FileChangeKind::Added,
            });
        } else if st.is_index_modified() {
            out.push(GitFileStatus {
                path: path.clone(),
                staged: true,
                kind: FileChangeKind::Modified,
            });
        } else if st.is_index_deleted() {
            out.push(GitFileStatus {
                path: path.clone(),
                staged: true,
                kind: FileChangeKind::Deleted,
            });
        } else if st.is_index_renamed() {
            out.push(GitFileStatus {
                path: path.clone(),
                staged: true,
                kind: FileChangeKind::Renamed,
            });
        }

        if st.is_wt_new() {
            out.push(GitFileStatus {
                path,
                staged: false,
                kind: FileChangeKind::Untracked,
            });
        } else if st.is_wt_modified() {
            out.push(GitFileStatus {
                path,
                staged: false,
                kind: FileChangeKind::Modified,
            });
        } else if st.is_wt_deleted() {
            out.push(GitFileStatus {
                path,
                staged: false,
                kind: FileChangeKind::Deleted,
            });
        } else if st.is_wt_renamed() {
            out.push(GitFileStatus {
                path,
                staged: false,
                kind: FileChangeKind::Renamed,
            });
        }
    }

    Ok(out)
}

pub fn stage_all(repo_path: &Path) -> Result<()> {
    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    let mut index = repo.index().map_err(map_git_err)?;
    index
        .add_all(["*"].iter(), IndexAddOption::DEFAULT, None)
        .map_err(map_git_err)?;
    index.update_all(["*"].iter(), None).map_err(map_git_err)?;
    index.write().map_err(map_git_err)?;
    Ok(())
}

pub fn stage_file(repo_path: &Path, rel_path: &str) -> Result<()> {
    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    let mut index = repo.index().map_err(map_git_err)?;
    let full = repo_path.join(rel_path);
    if full.exists() {
        index.add_path(Path::new(rel_path)).map_err(map_git_err)?;
    } else {
        index
            .remove_path(Path::new(rel_path))
            .map_err(map_git_err)?;
    }
    index.write().map_err(map_git_err)?;
    Ok(())
}

pub fn unstage_file(repo_path: &Path, rel_path: &str) -> Result<()> {
    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    if let Ok(head) = repo.head() {
        let obj = head.peel(git2::ObjectType::Commit).map_err(map_git_err)?;
        repo.reset_default(Some(&obj), [rel_path])
            .map_err(map_git_err)?;
    } else {
        let mut index = repo.index().map_err(map_git_err)?;
        index
            .remove_path(Path::new(rel_path))
            .map_err(map_git_err)?;
        index.write().map_err(map_git_err)?;
    }
    Ok(())
}

pub fn diff_text(repo_path: &Path, staged: bool) -> Result<String> {
    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    let mut opts = DiffOptions::new();
    let diff = if staged {
        let tree = repo.head().ok().and_then(|h| h.peel_to_tree().ok());
        repo.diff_tree_to_index(tree.as_ref(), None, Some(&mut opts))
            .map_err(map_git_err)?
    } else {
        repo.diff_index_to_workdir(None, Some(&mut opts))
            .map_err(map_git_err)?
    };

    let mut text = String::new();
    diff.print(git2::DiffFormat::Patch, |_delta, _hunk, line| {
        if let Ok(s) = std::str::from_utf8(line.content()) {
            let prefix = match line.origin() {
                '+' | '-' | ' ' => Some(line.origin()),
                _ => None,
            };
            if let Some(p) = prefix {
                text.push(p);
            }
            text.push_str(s);
        }
        true
    })
    .map_err(map_git_err)?;

    Ok(text)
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

    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    let mut index = repo.index().map_err(map_git_err)?;
    let tree_id = index.write_tree().map_err(map_git_err)?;
    let tree = repo.find_tree(tree_id).map_err(map_git_err)?;
    let sig = Signature::now(author_name, author_email).map_err(map_git_err)?;

    let oid = if let Ok(head) = repo.head() {
        let parent = head.peel_to_commit().map_err(map_git_err)?;
        repo.commit(Some("HEAD"), &sig, &sig, message, &tree, &[&parent])
            .map_err(map_git_err)?
    } else {
        repo.commit(Some("HEAD"), &sig, &sig, message, &tree, &[])
            .map_err(map_git_err)?
    };

    Ok(oid.to_string())
}

pub fn list_branches(repo_path: &Path) -> Result<Vec<BranchInfo>> {
    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    let mut out = Vec::new();

    for item in repo.branches(None).map_err(map_git_err)? {
        let (branch, btype) = item.map_err(map_git_err)?;
        let name = branch
            .name()
            .map_err(map_git_err)?
            .unwrap_or("")
            .to_string();
        let commit_sha = branch
            .get()
            .target()
            .map(|o| o.to_string())
            .unwrap_or_default();
        out.push(BranchInfo {
            name,
            commit_sha,
            is_head: branch.is_head(),
            is_remote: btype == BranchType::Remote,
            ahead: 0,
            behind: 0,
        });
    }

    Ok(out)
}

pub fn create_and_checkout_branch(repo_path: &Path, branch_name: &str) -> Result<()> {
    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    let head = repo.head().map_err(map_git_err)?;
    let target = head.peel_to_commit().map_err(map_git_err)?;
    repo.branch(branch_name, &target, false)
        .map_err(map_git_err)?;
    checkout_branch(repo_path, branch_name)
}

pub fn checkout_branch(repo_path: &Path, branch_name: &str) -> Result<()> {
    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    let refname = format!("refs/heads/{branch_name}");
    let obj = repo.revparse_single(&refname).map_err(map_git_err)?;
    repo.checkout_tree(&obj, None).map_err(map_git_err)?;
    repo.set_head(&refname).map_err(map_git_err)?;
    Ok(())
}

pub fn ensure_branch_checked_out(repo_path: &Path, branch_name: &str) -> Result<()> {
    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    let refname = format!("refs/heads/{branch_name}");
    if repo.find_reference(&refname).is_ok() {
        return checkout_branch(repo_path, branch_name);
    }
    if repo.head().is_ok() {
        return create_and_checkout_branch(repo_path, branch_name);
    }
    repo.set_head(&refname).map_err(map_git_err)?;
    Ok(())
}

pub fn list_commits(repo_path: &Path, limit: usize) -> Result<Vec<CommitInfo>> {
    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    let mut revwalk = repo.revwalk().map_err(map_git_err)?;
    if revwalk.push_head().is_err() {
        return Ok(Vec::new());
    }

    let mut out = Vec::new();
    for oid_res in revwalk.take(limit) {
        let oid = oid_res.map_err(map_git_err)?;
        let commit = repo.find_commit(oid).map_err(map_git_err)?;
        let sha = oid.to_string();
        let short_sha = sha.chars().take(7).collect();
        let author = commit.author();
        let ts_secs = commit.time().seconds();
        let timestamp: DateTime<Utc> = Utc
            .timestamp_opt(ts_secs, 0)
            .single()
            .unwrap_or_else(Utc::now);

        out.push(CommitInfo {
            sha,
            short_sha,
            message: commit.message().unwrap_or("").trim().to_string(),
            author_name: author.name().unwrap_or("Unknown").to_string(),
            author_email: author.email().unwrap_or("").to_string(),
            timestamp,
        });
    }

    Ok(out)
}

pub fn fetch_remote(repo_path: &Path, remote_name: &str, token: Option<&str>) -> Result<()> {
    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    let mut remote = repo.find_remote(remote_name).map_err(map_git_err)?;
    let mut opts = FetchOptions::new();
    opts.remote_callbacks(make_callbacks(token));
    remote
        .fetch(&[] as &[&str], Some(&mut opts), None)
        .map_err(map_git_err)?;
    Ok(())
}

pub fn pull_fast_forward(
    repo_path: &Path,
    remote_name: &str,
    branch_name: &str,
    token: Option<&str>,
) -> Result<()> {
    fetch_remote(repo_path, remote_name, token)?;
    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    let fetch_ref = format!("refs/remotes/{remote_name}/{branch_name}");
    let fetch_commit = repo
        .find_reference(&fetch_ref)
        .and_then(|r| r.peel_to_commit())
        .map_err(map_git_err)?;
    let annotated = repo
        .find_annotated_commit(fetch_commit.id())
        .map_err(map_git_err)?;

    let (analysis, _) = repo.merge_analysis(&[&annotated]).map_err(map_git_err)?;
    if analysis.is_up_to_date() {
        return Ok(());
    }
    if analysis.is_fast_forward() {
        let local_ref = format!("refs/heads/{branch_name}");
        if let Ok(mut reference) = repo.find_reference(&local_ref) {
            reference
                .set_target(fetch_commit.id(), "QletManage fast-forward pull")
                .map_err(map_git_err)?;
        }
        repo.set_head(&local_ref).map_err(map_git_err)?;
        repo.checkout_head(Some(git2::build::CheckoutBuilder::default().force()))
            .map_err(map_git_err)?;
        Ok(())
    } else {
        Err(QletError::Git(
            "Remote branch has diverged; fast-forward pull is not possible without merge or rebase"
                .to_string(),
        ))
    }
}

pub fn push_branch(
    repo_path: &Path,
    remote_name: &str,
    branch_name: &str,
    token: Option<&str>,
) -> Result<()> {
    let repo = Repository::open(repo_path).map_err(map_git_err)?;
    let mut remote = repo.find_remote(remote_name).map_err(map_git_err)?;
    let mut opts = PushOptions::new();
    opts.remote_callbacks(make_callbacks(token));
    let refspec = format!("refs/heads/{branch_name}:refs/heads/{branch_name}");
    remote
        .push(&[&refspec], Some(&mut opts))
        .map_err(map_git_err)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn init_commit_branch_and_push_to_bare_remote() {
        let remote_dir = TempDir::new().expect("remote dir");
        Repository::init_bare(remote_dir.path()).expect("init bare");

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
        assert_eq!(sha.len(), 40);

        push_branch(work_dir.path(), "origin", "main", None).expect("push");

        let commits = list_commits(work_dir.path(), 10).expect("commits");
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].message, "Initial commit");

        create_and_checkout_branch(work_dir.path(), "feature/ui").expect("branch");
        let branches = list_branches(work_dir.path()).expect("branches");
        assert!(branches.iter().any(|b| b.name == "feature/ui" && b.is_head));

        // Empty commit message rejected
        let err = commit(work_dir.path(), "   ", "Dev", "dev@example.com").expect_err("empty msg");
        assert!(matches!(err, QletError::Validation(_)));

        // Stage deletion via stage_all
        std::fs::remove_file(work_dir.path().join("README.md")).unwrap();
        stage_all(work_dir.path()).expect("stage deletion");
        let st = status(work_dir.path()).expect("status");
        assert!(st
            .iter()
            .any(|s| s.path == "README.md" && s.staged && s.kind == FileChangeKind::Deleted));

        // ensure_branch_checked_out creates a new branch when missing and checks out existing
        ensure_branch_checked_out(work_dir.path(), "release/v1").expect("ensure branch");
        let branches = list_branches(work_dir.path()).expect("branches");
        assert!(branches.iter().any(|b| b.name == "release/v1" && b.is_head));
    }
}
