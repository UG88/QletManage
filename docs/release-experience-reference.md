# QletManage — Release & Installation Experience Reference

> **Boundary Notice:** Observations below summarize publicly documented installation and distribution channels for MangoDisk (`https://mangodisk.app/`, `https://github.com/harry0703/MangoDisk`) as a UX benchmark for desktop polish. Any detail not publicly verified is marked **Unknown**. QletManage implements its own independent build, packaging, installer, and update pipeline.

## Publicly Observed MangoDisk Distribution

| Aspect | Observed Behavior | Status |
| :--- | :--- | :--- |
| **Supported OSes** | Windows (64-bit Windows 10+), macOS (Monterey 12.5+), Linux (source build documented) | Publicly documented |
| **Windows Channels** | `.exe` installer on GitHub Releases, WinGet (`MangoDisk.MangoDisk`), PowerShell install script | Publicly documented |
| **macOS Channels** | `.dmg` drag-to-Applications from GitHub Releases, Homebrew Cask | Publicly documented |
| **Linux Channels** | Source build via prerequisites (Node.js, pnpm, Rust/Tauri 2) | Publicly documented; prebuilt Linux packages unknown |
| **Code Signing / Notarization** | Not publicly verified in available summaries | **Unknown** |
| **Silent vs Interactive Upgrade** | Not publicly verified | **Unknown** |
| **Uninstall Data Preservation** | Not publicly verified | **Unknown** |
| **Auto-Update Mechanism** | Not publicly verified | **Unknown** |

## QletManage Independent Release Design

QletManage will implement:
1. **Windows:** WiX/NSIS-compatible installer specification + portable ZIP, Start Menu/Desktop shortcut options, safe in-place upgrade, and uninstaller that preserves user data (`%APPDATA%\QletManage`) by default with an explicit opt-in checkbox to remove app data.
2. **macOS:** Universal/arch-specific `.app` bundle + `.dmg` with drag-to-Applications layout, plus documented `codesign` and `notarytool` steps (never claimed complete without real Apple Developer credentials).
3. **Linux:** AppImage + `.deb` packaging definitions, `.desktop` entry, icon assets, and documented runtime dependencies (`libgtk-3`, `libxcb`, `libssl`, `libsecret`, etc.).
4. **First-Launch Onboarding:** Welcome screen, privacy/security explanation, optional GitHub connection, optional VirusTotal API key setup, theme selection, default staging folder, and "Skip and configure later".
5. **Updates:** Check GitHub Releases (or configured release channel) via HTTPS, verify SHA-256 checksums, display release notes, require user confirmation before applying, and never touch user project files.
