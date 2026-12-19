use qletmanage_core::{QletError, Result};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use zip::ZipArchive;

#[derive(Debug, Clone)]
pub struct ArchivePolicy {
    pub max_files: usize,
    pub max_total_bytes: u64,
    pub max_single_file_bytes: u64,
    pub max_nesting_depth: usize,
    pub allow_symlinks: bool,
}

impl Default for ArchivePolicy {
    fn default() -> Self {
        Self {
            max_files: 10_000,
            max_total_bytes: 512 * 1024 * 1024,       // 512 MiB
            max_single_file_bytes: 100 * 1024 * 1024, // 100 MiB
            max_nesting_depth: 16,
            allow_symlinks: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExtractionReport {
    pub extracted_files: Vec<PathBuf>,
    pub total_bytes: u64,
    pub skipped_directories: usize,
}

/// Safely extracts an untrusted ZIP archive into `dest_dir`, enforcing path traversal,
/// symlink, file count, nesting depth, and decompression-bomb limits.
pub fn extract_zip_safely(
    archive_path: &Path,
    dest_dir: &Path,
    policy: &ArchivePolicy,
) -> Result<ExtractionReport> {
    fs::create_dir_all(dest_dir)?;
    let canonical_dest = fs::canonicalize(dest_dir)?;

    let file = File::open(archive_path)?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| QletError::UnsafeArchive(format!("Invalid ZIP archive: {e}")))?;

    if archive.len() > policy.max_files {
        return Err(QletError::UnsafeArchive(format!(
            "Archive contains {} entries, exceeding max_files limit of {}",
            archive.len(),
            policy.max_files
        )));
    }

    let mut total_written: u64 = 0;
    let mut extracted_files = Vec::new();
    let mut skipped_directories = 0;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| QletError::UnsafeArchive(format!("Failed reading ZIP entry {i}: {e}")))?;

        if entry.is_symlink() && !policy.allow_symlinks {
            return Err(QletError::UnsafeArchive(format!(
                "Symlink entry '{}' rejected by archive policy",
                entry.name()
            )));
        }

        // Check Unix mode bits for symlink as well (0120000 = S_IFLNK)
        if let Some(mode) = entry.unix_mode() {
            if (mode & 0o170000) == 0o120000 && !policy.allow_symlinks {
                return Err(QletError::UnsafeArchive(format!(
                    "Symlink mode entry '{}' rejected by archive policy",
                    entry.name()
                )));
            }
        }

        let rel_path = sanitize_relative_path(entry.name(), policy.max_nesting_depth)?;
        let out_path = canonical_dest.join(&rel_path);

        if !out_path.starts_with(&canonical_dest) {
            return Err(QletError::UnsafeArchive(format!(
                "Path traversal detected for '{}'",
                entry.name()
            )));
        }

        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
            skipped_directories += 1;
            continue;
        }

        if entry.size() > policy.max_single_file_bytes {
            return Err(QletError::UnsafeArchive(format!(
                "Entry '{}' declared size {} exceeds single-file limit {}",
                entry.name(),
                entry.size(),
                policy.max_single_file_bytes
            )));
        }

        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
            let canonical_parent = fs::canonicalize(parent)?;
            if !canonical_parent.starts_with(&canonical_dest) {
                return Err(QletError::UnsafeArchive(format!(
                    "Symlink parent traversal detected for '{}'",
                    entry.name()
                )));
            }
        }

        let entry_name = entry.name().to_string();
        let copy_res = {
            let mut out_file = File::create(&out_path)?;
            copy_with_limits(
                &mut entry,
                &mut out_file,
                policy.max_single_file_bytes,
                policy.max_total_bytes.saturating_sub(total_written),
                &entry_name,
            )
        };
        let written = match copy_res {
            Ok(w) => w,
            Err(e) => {
                let _ = fs::remove_file(&out_path);
                return Err(e);
            }
        };

        total_written = total_written.saturating_add(written);
        extracted_files.push(out_path);
    }

    Ok(ExtractionReport {
        extracted_files,
        total_bytes: total_written,
        skipped_directories,
    })
}

fn sanitize_relative_path(raw: &str, max_depth: usize) -> Result<PathBuf> {
    if raw.contains('\0') {
        return Err(QletError::UnsafeArchive(
            "Null byte in archive entry path".to_string(),
        ));
    }

    // Normalize Windows/Unix separators before inspecting components.
    let normalized = raw.replace('\\', "/");
    let path = Path::new(&normalized);
    let mut clean = PathBuf::new();
    let mut depth = 0usize;

    for comp in path.components() {
        match comp {
            Component::Normal(part) => {
                let s = part.to_string_lossy();
                if s.contains(':')
                    || is_windows_reserved_name(&s)
                    || s.ends_with(' ')
                    || s.ends_with('.')
                {
                    return Err(QletError::UnsafeArchive(format!(
                        "Unsafe or reserved filename in '{raw}'"
                    )));
                }
                depth += 1;
                if depth > max_depth {
                    return Err(QletError::UnsafeArchive(format!(
                        "Archive entry '{raw}' exceeds max nesting depth {max_depth}"
                    )));
                }
                clean.push(part);
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(QletError::UnsafeArchive(format!(
                    "Unsafe path component in '{raw}'"
                )));
            }
        }
    }

    if clean.as_os_str().is_empty() {
        return Err(QletError::UnsafeArchive(
            "Empty archive entry path".to_string(),
        ));
    }

    Ok(clean)
}

fn is_windows_reserved_name(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    matches!(
        base.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn copy_with_limits<R: Read, W: io::Write>(
    reader: &mut R,
    writer: &mut W,
    max_single: u64,
    remaining_total: u64,
    entry_name: &str,
) -> Result<u64> {
    let mut buf = [0u8; 32 * 1024];
    let mut written: u64 = 0;

    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        written = written.saturating_add(n as u64);
        if written > max_single {
            return Err(QletError::UnsafeArchive(format!(
                "Decompressed size of '{entry_name}' exceeded single-file limit {max_single}"
            )));
        }
        if written > remaining_total {
            return Err(QletError::UnsafeArchive(
                "Archive exceeded total uncompressed size limit".to_string(),
            ));
        }
        writer.write_all(&buf[..n])?;
    }

    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn build_zip(entries: &[(&str, &[u8])]) -> (TempDir, PathBuf) {
        let dir = TempDir::new().expect("tempdir");
        let zip_path = dir.path().join("test.zip");
        let file = File::create(&zip_path).expect("create zip");
        let mut writer = ZipWriter::new(file);
        let opts = SimpleFileOptions::default();
        for (name, data) in entries {
            writer.start_file(*name, opts).expect("start file");
            writer.write_all(data).expect("write data");
        }
        writer.finish().expect("finish zip");
        (dir, zip_path)
    }

    #[test]
    fn extracts_valid_nested_zip() {
        let (_src, zip_path) =
            build_zip(&[("src/main.rs", b"fn main() {}"), ("README.md", b"# Hello")]);
        let dst = TempDir::new().expect("dst");
        let report =
            extract_zip_safely(&zip_path, dst.path(), &ArchivePolicy::default()).expect("extract");
        assert_eq!(report.extracted_files.len(), 2);
        assert!(dst.path().join("src/main.rs").exists());
        assert!(dst.path().join("README.md").exists());
    }

    #[test]
    fn rejects_zip_slip_traversal() {
        let (_src, zip_path) = build_zip(&[("../../evil.txt", b"pwned")]);
        let dst = TempDir::new().expect("dst");
        let err = extract_zip_safely(&zip_path, dst.path(), &ArchivePolicy::default())
            .expect_err("must reject zip slip");
        assert!(matches!(err, QletError::UnsafeArchive(_)));
    }

    #[test]
    fn rejects_total_size_bomb() {
        let payload = vec![b'A'; 4096];
        let (_src, zip_path) = build_zip(&[("big.bin", &payload)]);
        let dst = TempDir::new().expect("dst");
        let policy = ArchivePolicy {
            max_total_bytes: 1024,
            ..Default::default()
        };
        let err = extract_zip_safely(&zip_path, dst.path(), &policy).expect_err("must reject bomb");
        assert!(matches!(err, QletError::UnsafeArchive(_)));
    }

    #[test]
    fn rejects_excessive_nesting_depth() {
        let (_src, zip_path) = build_zip(&[("a/b/c/d/e/file.txt", b"hi")]);
        let dst = TempDir::new().expect("dst");
        let policy = ArchivePolicy {
            max_nesting_depth: 3,
            ..Default::default()
        };
        let err = extract_zip_safely(&zip_path, dst.path(), &policy).expect_err("must reject deep");
        assert!(matches!(err, QletError::UnsafeArchive(_)));
    }

    #[test]
    fn rejects_windows_traversal_drive_root_null_and_reserved_names() {
        for bad in [
            "..\\..\\evil.txt",
            "C:\\evil.txt",
            "C:evil.txt",
            "/etc/passwd",
            "good.txt\0.evil",
            "CON.txt",
            "sub/nul",
            "trailing.",
        ] {
            let (_src, zip_path) = build_zip(&[(bad, b"x")]);
            let dst = TempDir::new().expect("dst");
            let err = extract_zip_safely(&zip_path, dst.path(), &ArchivePolicy::default())
                .expect_err(&format!("must reject '{bad}'"));
            assert!(matches!(err, QletError::UnsafeArchive(_)));
        }
    }

    #[test]
    fn rejects_symlink_unix_mode_and_cleans_up_bomb_partial_file() {
        let dir = TempDir::new().expect("tempdir");
        let zip_path = dir.path().join("sym.zip");
        {
            let file = File::create(&zip_path).expect("create zip");
            let mut writer = ZipWriter::new(file);
            writer
                .add_symlink("link", "/etc/passwd", SimpleFileOptions::default())
                .expect("add symlink");
            writer.finish().expect("finish zip");
        }
        let dst = TempDir::new().expect("dst");
        let err = extract_zip_safely(&zip_path, dst.path(), &ArchivePolicy::default())
            .expect_err("must reject symlink");
        assert!(matches!(err, QletError::UnsafeArchive(_)));

        // Single-file bomb must not leave partial file behind
        let payload = vec![b'B'; 2048];
        let (_src, bomb_zip) = build_zip(&[("bomb.bin", &payload)]);
        let bomb_dst = TempDir::new().expect("bomb dst");
        let policy = ArchivePolicy {
            max_single_file_bytes: 512,
            ..Default::default()
        };
        let err = extract_zip_safely(&bomb_zip, bomb_dst.path(), &policy)
            .expect_err("must reject single file bomb");
        assert!(matches!(err, QletError::UnsafeArchive(_)));
        assert!(!bomb_dst.path().join("bomb.bin").exists());
    }
}
