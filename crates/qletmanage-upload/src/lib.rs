use blake3::Hasher as Blake3Hasher;
use qletmanage_archive::{extract_zip_safely, ArchivePolicy};
use qletmanage_core::{ConflictPolicy, QletError, Result, ScanStatus, StagedUploadItem};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct ExclusionConfig {
    pub patterns: Vec<String>,
    pub max_file_size_bytes: u64,
}

impl Default for ExclusionConfig {
    fn default() -> Self {
        Self {
            patterns: vec![
                ".git/".to_string(),
                "node_modules/".to_string(),
                "target/".to_string(),
                ".venv/".to_string(),
                "__pycache__/".to_string(),
                ".DS_Store".to_string(),
                "Thumbs.db".to_string(),
            ],
            max_file_size_bytes: 95 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StagingSummary {
    pub staging_root: PathBuf,
    pub items: Vec<StagedUploadItem>,
    pub included_count: usize,
    pub excluded_count: usize,
    pub duplicate_count: usize,
    pub included_bytes: u64,
}

/// Stages dropped folders, ZIP archives, and individual files into `staging_root`,
/// preserving nested directories, computing SHA-256 + BLAKE3 hashes, detecting duplicates,
/// and marking (never silently dropping) excluded entries.
pub fn stage_inputs(
    inputs: &[PathBuf],
    staging_root: &Path,
    exclusions: &ExclusionConfig,
) -> Result<StagingSummary> {
    if inputs.is_empty() {
        return Err(QletError::Validation(
            "No files, folders, or archives selected".to_string(),
        ));
    }

    fs::create_dir_all(staging_root)?;
    let mut items = Vec::new();
    let mut seen_hashes: HashMap<String, String> = HashMap::new();

    for (idx, input) in inputs.iter().enumerate() {
        if !input.exists() {
            return Err(QletError::Validation(format!(
                "Input path does not exist: {}",
                input.display()
            )));
        }

        if input.is_dir() {
            let root_name = input
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("folder");
            let base_parent = if inputs.len() > 1 {
                Some(root_name)
            } else {
                None
            };
            collect_directory(
                input,
                base_parent,
                staging_root,
                exclusions,
                &mut seen_hashes,
                &mut items,
            )?;
        } else if input
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("zip"))
            .unwrap_or(false)
        {
            let stem = input
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("archive");
            let extract_dir = staging_root.join(format!("_extracted_{idx}_{stem}"));
            if extract_dir.exists() {
                fs::remove_dir_all(&extract_dir)?;
            }
            extract_zip_safely(input, &extract_dir, &ArchivePolicy::default())?;
            let prefix = if inputs.len() > 1 { Some(stem) } else { None };
            collect_directory(
                &extract_dir,
                prefix,
                staging_root,
                exclusions,
                &mut seen_hashes,
                &mut items,
            )?;
        } else if input.is_file() {
            let name = input
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("file.bin");
            let item = build_staged_item(
                input,
                name.to_string(),
                staging_root,
                exclusions,
                &mut seen_hashes,
            )?;
            items.push(item);
        }
    }

    let included_count = items.iter().filter(|i| !i.excluded).count();
    let excluded_count = items.iter().filter(|i| i.excluded).count();
    let duplicate_count = items.iter().filter(|i| i.is_duplicate_of.is_some()).count();
    let included_bytes = items
        .iter()
        .filter(|i| !i.excluded)
        .map(|i| i.size_bytes)
        .sum();

    Ok(StagingSummary {
        staging_root: staging_root.to_path_buf(),
        items,
        included_count,
        excluded_count,
        duplicate_count,
        included_bytes,
    })
}

fn collect_directory(
    dir: &Path,
    prefix: Option<&str>,
    staging_root: &Path,
    exclusions: &ExclusionConfig,
    seen_hashes: &mut HashMap<String, String>,
    items: &mut Vec<StagedUploadItem>,
) -> Result<()> {
    for entry in WalkDir::new(dir).follow_links(false).into_iter() {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(dir)
            .unwrap_or(entry.path())
            .to_string_lossy()
            .replace('\\', "/");

        let rel_path = match prefix {
            Some(p) => format!("{p}/{rel}"),
            None => rel,
        };

        let item = build_staged_item(
            entry.path(),
            rel_path,
            staging_root,
            exclusions,
            seen_hashes,
        )?;
        items.push(item);
    }
    Ok(())
}

fn build_staged_item(
    source_path: &Path,
    relative_path: String,
    staging_root: &Path,
    exclusions: &ExclusionConfig,
    seen_hashes: &mut HashMap<String, String>,
) -> Result<StagedUploadItem> {
    let meta = fs::metadata(source_path)?;
    let size_bytes = meta.len();
    let (sha256, blake3) = hash_file(source_path)?;

    let mut exclusion_reason = match_exclusion(&relative_path, exclusions);
    if exclusion_reason.is_none() && size_bytes > exclusions.max_file_size_bytes {
        exclusion_reason = Some(format!(
            "Exceeds max file size ({} MiB)",
            exclusions.max_file_size_bytes / (1024 * 1024)
        ));
    }

    let excluded = exclusion_reason.is_some();
    let is_duplicate_of = seen_hashes.get(&sha256).cloned();
    if is_duplicate_of.is_none() {
        seen_hashes.insert(sha256.clone(), relative_path.clone());
    }

    let dest = staging_root.join(&relative_path);
    if !excluded && source_path != dest {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source_path, &dest)?;
    }

    Ok(StagedUploadItem {
        relative_path,
        source_path: source_path.to_path_buf(),
        size_bytes,
        sha256,
        blake3,
        excluded,
        exclusion_reason,
        is_duplicate_of,
        scan_status: ScanStatus::NotScanned,
    })
}

fn match_exclusion(rel_path: &str, config: &ExclusionConfig) -> Option<String> {
    for pat in &config.patterns {
        let p = pat.trim();
        if p.is_empty() {
            continue;
        }
        if p.ends_with('/') {
            let dir_name = p.trim_end_matches('/');
            if rel_path == dir_name
                || rel_path.starts_with(p)
                || rel_path.contains(&format!("/{dir_name}/"))
            {
                return Some(format!("Matches exclusion rule '{p}'"));
            }
        } else if rel_path == p || rel_path.ends_with(&format!("/{p}")) {
            return Some(format!("Matches exclusion rule '{p}'"));
        }
    }
    None
}

fn hash_file(path: &Path) -> Result<(String, String)> {
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    let mut sha = Sha256::new();
    let mut b3 = Blake3Hasher::new();
    let mut buf = [0u8; 32 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        sha.update(&buf[..n]);
        b3.update(&buf[..n]);
    }
    Ok((
        hex::encode(sha.finalize()),
        b3.finalize().to_hex().to_string(),
    ))
}

pub fn copy_staged_to_repo(
    summary: &StagingSummary,
    repo_root: &Path,
    policy: ConflictPolicy,
) -> Result<(usize, usize)> {
    let mut copied = 0usize;
    let mut skipped = 0usize;

    let canonical_repo = fs::canonicalize(repo_root)?;

    for item in &summary.items {
        if item.excluded {
            continue;
        }
        let rel = Path::new(&item.relative_path);
        if rel.is_absolute()
            || rel.components().any(|c| {
                matches!(
                    c,
                    std::path::Component::ParentDir
                        | std::path::Component::RootDir
                        | std::path::Component::Prefix(_)
                )
            })
        {
            return Err(QletError::SecurityBlocked(format!(
                "Unsafe staged relative path '{}' rejected",
                item.relative_path
            )));
        }
        let src = summary.staging_root.join(rel);
        let mut dst = canonical_repo.join(rel);

        if dst.exists() {
            match policy {
                ConflictPolicy::Skip => {
                    skipped += 1;
                    continue;
                }
                ConflictPolicy::KeepBoth => {
                    let stem = dst
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("file")
                        .to_string();
                    let ext = dst
                        .extension()
                        .and_then(|s| s.to_str())
                        .map(|s| s.to_string());
                    let mut n = 1usize;
                    loop {
                        let suffix = if n == 1 {
                            "qletcopy".to_string()
                        } else {
                            format!("qletcopy{n}")
                        };
                        let new_name = match &ext {
                            Some(e) => format!("{stem}.{suffix}.{e}"),
                            None => format!("{stem}.{suffix}"),
                        };
                        dst.set_file_name(new_name);
                        if !dst.exists() {
                            break;
                        }
                        n += 1;
                    }
                }
                ConflictPolicy::Overwrite | ConflictPolicy::Ask => {}
            }
        }

        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&src, &dst)?;
        copied += 1;
    }

    Ok((copied, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    #[test]
    fn stages_zip_and_detects_exclusions_and_duplicates() {
        let src_dir = TempDir::new().unwrap();
        let zip_path = src_dir.path().join("project.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut zw = ZipWriter::new(file);
            let opts = SimpleFileOptions::default();
            zw.start_file("src/main.rs", opts).unwrap();
            zw.write_all(b"fn main() {}").unwrap();
            zw.start_file("src/dup.rs", opts).unwrap();
            zw.write_all(b"fn main() {}").unwrap();
            zw.start_file("target/debug/app.exe", opts).unwrap();
            zw.write_all(b"MZ").unwrap();
            zw.finish().unwrap();
        }

        let staging = TempDir::new().unwrap();
        let summary =
            stage_inputs(&[zip_path], staging.path(), &ExclusionConfig::default()).unwrap();

        assert_eq!(summary.included_count, 2);
        assert_eq!(summary.excluded_count, 1);
        assert_eq!(summary.duplicate_count, 1);
    }

    #[test]
    fn copy_policies_keep_both_and_reject_traversal() {
        let src_dir = TempDir::new().unwrap();
        let f1 = src_dir.path().join("hello.txt");
        std::fs::write(&f1, b"new-content").unwrap();

        let staging = TempDir::new().unwrap();
        let summary = stage_inputs(&[f1], staging.path(), &ExclusionConfig::default()).unwrap();

        let repo = TempDir::new().unwrap();
        std::fs::write(repo.path().join("hello.txt"), b"original").unwrap();

        // Skip
        let (copied, skipped) =
            copy_staged_to_repo(&summary, repo.path(), ConflictPolicy::Skip).unwrap();
        assert_eq!((copied, skipped), (0, 1));
        assert_eq!(
            std::fs::read(repo.path().join("hello.txt")).unwrap(),
            b"original"
        );

        // KeepBoth twice -> .qletcopy.txt and .qletcopy2.txt
        copy_staged_to_repo(&summary, repo.path(), ConflictPolicy::KeepBoth).unwrap();
        copy_staged_to_repo(&summary, repo.path(), ConflictPolicy::KeepBoth).unwrap();
        assert!(repo.path().join("hello.qletcopy.txt").exists());
        assert!(repo.path().join("hello.qletcopy2.txt").exists());

        // Traversal blocked
        let mut evil = summary.clone();
        evil.items[0].relative_path = "../evil.txt".to_string();
        let err = copy_staged_to_repo(&evil, repo.path(), ConflictPolicy::Overwrite)
            .expect_err("must reject traversal");
        assert!(matches!(err, QletError::SecurityBlocked(_)));
    }
}
