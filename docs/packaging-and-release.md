# QletManage — Packaging, Installer, Signing & Update Guide

## 1. Platform Support Matrix

| Platform | Target | Status | Notes |
| :--- | :--- | :--- | :--- |
| **Windows 10/11 (x86_64)** | `x86_64-pc-windows-msvc` | Built & tested locally | Uses native WinHTTP/Schannel for `git2`, `rustls` for `reqwest`, Windows Credential Manager via `keyring`. |
| **Linux (x86_64)** | `x86_64-unknown-linux-gnu` | Configured in CI | Requires `libgtk-3-dev`, `libxcb-render0-dev`, `libxcb-shape0-dev`, `libxcb-xfixes0-dev`, `libxkbcommon-dev`, `libssl-dev`, `libsecret-1-dev`, `pkg-config`. |
| **macOS (Apple Silicon & Intel)** | `aarch64-apple-darwin`, `x86_64-apple-darwin` | Configured in CI | Uses macOS Keychain via `keyring` and native `eframe` Metal/OpenGL context. |

> **Honest Verification Notice:** Local compilation and tests in this environment were executed on Windows. Linux and macOS builds are configured in `.github/workflows/ci.yml` and must be verified on their respective runners. Code signing and Apple notarization are **not** active until real signing certificates/credentials are provisioned in CI secrets.

## 2. Windows Installer & Uninstaller

- Installer definition: [qletmanage-installer.iss](file:///g:/Projects/Softwares/QletManage/packaging/windows/qletmanage-installer.iss) (Inno Setup 6).
- **Install location:** `{autopf}\QletManage`.
- **Shortcuts:** Start Menu entry by default; optional Desktop shortcut task.
- **Upgrades:** Installs over existing versions safely without touching `%LOCALAPPDATA%\QletManage`.
- **Uninstall:** Removes application binaries and shortcuts while **preserving user data** (`qletmanage.sqlite`, staging directory, and OS keychain entries) by default. During uninstall, an explicit confirmation dialog offers the user the choice to also remove application data.
- **Code Signing (when certificate is available):**
  ```powershell
  signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /f QletManageCert.pfx /p $env:CERT_PASS Output\QletManage-Setup.exe
  ```

## 3. macOS Distribution (DMG, Signing & Notarization)

1. Build universal or architecture-specific binary:
   ```bash
   cargo build --release -p qletmanage-app --target aarch64-apple-darwin
   ```
2. Assemble `QletManage.app` bundle with `Contents/MacOS/qletmanage` and `Contents/Info.plist`.
3. Create `.dmg` with an `Applications` symlink for drag-to-Applications installation:
   ```bash
   hdiutil create -volname "QletManage" -srcfolder dist/dmg_root -ov -format UDZO QletManage-macOS.dmg
   ```
4. Sign and notarize (requires Apple Developer ID Application certificate & App Store Connect API key):
   ```bash
   codesign --force --deep --options runtime --sign "Developer ID Application: <ORG>" QletManage.app
   xcrun notarytool submit QletManage-macOS.dmg --keychain-profile "AC_PROFILE" --wait
   xcrun stapler staple QletManage-macOS.dmg
   ```
5. **Uninstall:** Drag `QletManage.app` to Trash. User data remains in `~/Library/Application Support/dev.qletmanage.QletManage` unless manually deleted.

## 4. Linux Distribution (AppImage / Native Packages)

- Desktop entry: [qletmanage.desktop](file:///g:/Projects/Softwares/QletManage/packaging/linux/qletmanage.desktop)
- **Runtime dependencies (Debian/Ubuntu):**
  `libgtk-3-0`, `libxcb1`, `libxkbcommon0`, `libssl3`, `libsecret-1-0`
- **Install desktop entry:**
  ```bash
  install -Dm755 target/release/qletmanage /usr/local/bin/qletmanage
  install -Dm644 packaging/linux/qletmanage.desktop ~/.local/share/applications/qletmanage.desktop
  ```
- **Uninstall:** Remove `/usr/local/bin/qletmanage` and the `.desktop` file; user data in `~/.local/share/qletmanage` is preserved unless explicitly removed.

## 5. Update Mechanism

- QletManage checks the configured release channel over HTTPS.
- Downloaded release artifacts must match published SHA-256 checksums before prompting the user to install.
- Updates never overwrite user project directories, local Git repositories, or SQLite history.
