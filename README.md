# QletManage

**QletManage** is an independent, cross-platform, Rust-native desktop application for GitHub repository management, folder and ZIP publishing, Git workflows, project analysis, and security scanning.

## Features

- **GitHub Integration:** Multi-account authentication, repository browser, repository creation, branch/tag/release/PR/issue/Actions inspection, and repository settings management.
- **Upload Center:** Drag-and-drop folders, ZIP archives, and individual files with safe ZIP Slip/bomb-protected extraction, file tree preview, visible exclusion rules, conflict handling, and guided create-and-publish flows.
- **Git Workflows:** Native `git2` staging, diffs, commits, branches, fetch/pull/push, and remote commit verification.
- **Security Center:** Local secret/credential scanning (API keys, tokens, private keys, cloud/DB credentials) and hash-first VirusTotal reputation lookups with explicit consent before any file submission.
- **Project Analyzer:** Automatic ecosystem detection (Rust, Python, Node.js, Go, Java, C/C++, .NET, etc.), build artifact detection, and editable `README.md` / `.gitignore` drafts.
- **Activity & Automation:** Persistent SQLite activity log, automation rules, notification center, and OS keychain credential storage.

## Workspace Architecture

- `crates/qletmanage-app`: Desktop binary entry point (`eframe`), background worker orchestration, and first-launch onboarding.
- `crates/qletmanage-ui`: Reusable `egui` design system, warm charcoal/amber theme tokens, app shell, and screens.
- `crates/qletmanage-core`: Domain models, configuration, error types, and shared state contracts.
- `crates/qletmanage-github`: Official GitHub REST API client and multi-account management.
- `crates/qletmanage-git`: Native `git2` repository operations (status, diff, stage, commit, branch, fetch, pull, push).
- `crates/qletmanage-upload`: Upload queue, exclusion rules, duplicate detection, and conflict resolution.
- `crates/qletmanage-archive`: Untrusted ZIP extraction with ZIP Slip, symlink, nesting depth, file count, and size-bomb guards.
- `crates/qletmanage-security`: Local secret scanner and security report generator.
- `crates/qletmanage-virustotal`: Official VirusTotal v3 API client (hash-first lookup, explicit-consent file upload, rate-limit handling).
- `crates/qletmanage-project-analyzer`: Language/framework detection and `README.md` / `.gitignore` draft generation.
- `crates/qletmanage-database`: SQLite persistence (`rusqlite`) for activity logs, scan history, and settings.
- `crates/qletmanage-platform`: OS credential storage (`keyring`), staging paths, and update/platform helpers.

## Building & Testing

```bash
cargo fmt --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo run -p qletmanage-app
```

See [docs/packaging-and-release.md](docs/packaging-and-release.md) for Windows, macOS, and Linux packaging, signing, and update details.
