# Microsoft Store package

Download Engine keeps both Windows distribution formats:

- Inno Setup installer and portable ZIP for GitHub/website downloads.
- MSIX for submission to Microsoft Store. Preparing this package does not publish it.

Both use the same Rust application and interface. The MSIX includes the desktop,
native browser host, CLI, torrent helper, browser extensions, bundled Lua plugins,
FFmpeg and the same source/license notices as the portable payload.

## Build

The public package identity in `installer/msix/identity.json` comes from Partner
Center's **Product management > Product identity**. Keep the name, publisher and
publisher display name exactly as assigned. These are public identifiers, not
credentials. Do not commit signing keys or Partner Center credentials.

Build from a clean checkout of the matching `v<version>` tag with the existing
Windows SDK (MakeAppx) and normal project build prerequisites.

```powershell
./scripts/Build-MSIX.ps1
# Reuse binaries recorded by a public Windows packager for this exact commit.
./scripts/Build-MSIX.ps1 -SkipBuild
```

The script reuses the existing clean portable packaging process, strips the
portable profile marker and manual registration script, adds the Store manifest
and correctly sized icons, and runs MakeAppx with validation enabled. It does not
read the stateful `dist/IDM-EX-UnsignedDev` directory or include personal downloads,
profiles or credentials. It installs nothing and does not change certificate trust.

Outputs go to `dist/msix/`:

- `DownloadEngine-<version>-x64-StoreUpload.msix`
- `SHA256SUMS-MSIX-<version>`

The package version is `<major>.<minor>.<patch>.0`; the Store reserves the fourth
component. The current manifest supports Windows 10 build 19041 and newer, x64.
Continue using `scripts/Build-Installer.ps1` for the separate Inno Setup installer.

The manifest declares Microsoft's `Microsoft.VCLibs.140.00.UWPDesktop` framework
(minimum 14.0.30704.0), which supplies the `VCRUNTIME140.dll` imported by our MSVC
binaries. Microsoft Store installs and services this dependency. Local sideload
tests must already have a compatible framework; the build script does not download
or install one.

**The local Store-upload package is unsigned.** An `.msix` extension is not a
signature. Microsoft signs the package after certification; this does not sign
the separate GitHub installer. Do not publish the unsigned upload as a signed,
direct-install download. Local installation tests require an isolated development
environment and appropriate development signing/registration.

## Differences in the Store installation

- Microsoft Store manages application updates. The app's update dialog opens the
  Store update page; automatic GitHub version checks are skipped for packaged apps.
- Windows owns the `.torrent` and `magnet:` registrations. They open the existing
  review flow, and never enable torrents or replace a default app without consent.
- The Windows startup task is disabled initially. Enabling it uses the Windows
  StartupTask API; a choice disabled by the user in Task Manager is respected.
- The Store edition stores its queue in the package's private LocalState folder under Download Engine.
- The browser extension (3.22.3 or later) connects through an authenticated loopback connection. The Store edition does not register an external native host.
- Bundled plugins are read-only. Use **Install from file** in Extensions to add custom plugins and review their permissions.

### Connect a browser

1. Install the Download Engine extension in the browser. Open **Tools → Browser setup** in the desktop app.
2. Choose **Copy pairing code**. In the extension popup, select **Manage connection → Use the Microsoft Store app**, paste the code and choose **Pair browser**. Each code works once for five minutes. Generate a separate code for each browser. Installer and portable copies use their existing browser connection.
3. On a page with a supported video, click the blue **Download video** button to review its files or streams in the desktop app. If the desktop is closed, the button offers **Open Download Engine**. Choose it and allow Windows to open the app. Review the files before confirming a download.

Use **Disconnect all browsers** in the desktop app to revoke the pairings. When switching back to a regular desktop installation, choose **Use native messaging again** in the extension. The Inno Setup and portable editions continue to use native messaging.

### Keep an earlier queue

Exit the earlier app, including its tray icon, before opening the Store edition. On first launch the Store app offers to copy the earlier queue. Choose **Yes** to copy the database and application-owned transfer data. The app prefers a previous Download Engine queue and also recognizes the older IDM_EX name. The old queue and its files stay in place. Choose **No** for an empty Store queue.

Existing jobs keep their saved output directories. Keep those directories and any files in them available until the transfers finish. Using the same output file in both editions at once can cause a conflict. Uninstalling the Store app removes its private profile, including its unfinished transfers.
