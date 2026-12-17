# QuarkFold on Windows

[Windows x64 Setup](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Windows-x64-Setup.exe) · [Portable ZIP](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Windows-x64.zip) · [Desktop guide](../../docs/desktop/README.md) · [Release checksums](https://github.com/La2o/QuarkFold/releases/latest/download/SHA256SUMS.txt)

## Setup from 0.11.1

On Windows 11, the modern File Explorer menu is part of the required program component. Setup and in-app updates check its status and version. If it needs installing or updating, Windows requests administrator approval for the embedded unsigned MSIX. Approve for the same Windows account. Cancelling stops the upgrade before the app is replaced. The checkbox affects only the classic menu. Uninstall removes the matching managed package. Portable ZIPs remain registration-free.

## Older packages through 0.11.0

| Package | What it provides | How to update |
| --- | --- | --- |
| **Setup** | Desktop app, CLI, Start menu shortcut, Open with and optional classic Explorer commands for your account | Click the update notice in an installed 0.6.0 or newer copy, or run the latest Setup. |
| **Portable ZIP** | Desktop app and CLI in a folder of your choice | Extract a new copy and run `quarkfold-desktop.exe`. |
| **Explorer preview** | Optional Windows 11 modern context menu with a separate copy of the desktop app | Update the MSIX separately. This unsigned package requires administrator approval. |

## Open an archive by double-clicking

After running Setup, right-click a ZIP and select **Open with → Choose another app → QuarkFold**. Choose **Always** to make QuarkFold the default for ZIP, or **Just once** to try it. Repeat for other extensions you want to change. Setup preserves your current choices.

Windows looks at the last suffix. A file ending in `.tar.gz` shares the Open with list for `.gz`. QuarkFold supports the compressed TAR archive. A standalone gzip stream needs a different reader. Consider **Just once** if you use both.

## Create or extract from Explorer

Select one or more files or folders and choose **QuarkFold → Create archive**. To extract, select one supported archive and choose **QuarkFold → Extract archive**. Both commands open a dialog so you can review the operation and destination.

| Symptom | What to check |
| --- | --- |
| QuarkFold is missing from the first Windows 11 menu | Use **Show more options** or Shift + right-click for the classic menu. The optional preview can appear under **App extensions**. |
| No classic menu entry | Run Setup again and enable Explorer actions. A portable copy alone does not register them. |
| Double-click still opens another application | Use **Open with** and choose **Always** for that extension. Menu actions and file defaults are independent. |
| A large selection fails to open | Select the items inside QuarkFold and use **Add** to avoid Windows command-line length limits. |
| The menu opens an older version | Check the title bar. The optional Windows 11 preview contains its own executable. Update it separately or use the classic menu. |

## Updates and removal

The app checks GitHub at startup. The bottom-right button changes when a newer stable release is available. Click to download. The installed app checks the size, SHA-256 digest and QuarkFold update signature before starting Setup. Finish your jobs and close other QuarkFold windows and CLI processes first.

The update signature is specific to QuarkFold. Windows may still report an unknown publisher. See [update verification](UPDATES.md) for details.

Remove the main installation in **Settings → Apps → Installed apps**. For older standalone packages, see the [Windows 11 preview instructions](../../GUIDE.md#install-on-windows).

## For maintainers

[Build instructions](../../README.md#development) · [Installer source](setup.nsi) · [Open with registration](associations.nsh) · [Explorer extension](explorer/command.cpp) · [Signing and update tests](UPDATES.md)

The [installer integration test](test-install.ps1) upgrades a pinned predecessor, checks the installed payload and registry entries, switches classic menus off and on, then uninstalls. On Windows 11 clients it also checks the registered package and bundled desktop through reinstall and removal. Windows Server runners exercise only the classic menu. Run in a disposable profile. Before wide distribution, migrate the preview identity to a [trusted signed MSIX](https://learn.microsoft.com/en-us/windows/msix/package/unsigned-package).
