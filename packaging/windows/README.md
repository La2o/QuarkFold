# QuarkFold on Windows

[Windows x64 Setup](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Windows-x64-Setup.exe) · [Portable ZIP](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Windows-x64.zip) · [Desktop guide](../../docs/desktop/README.md) · [Release checksums](https://github.com/La2o/QuarkFold/releases/latest/download/SHA256SUMS.txt)

## Setup from 0.11.1

On Windows 11, the modern File Explorer menu is part of the required program component. Setup and in-app updates check its status and version. The checkbox affects only the classic menu. Uninstall removes the matching managed package. Portable ZIPs remain registration-free.

Current unsigned builds request Windows administrator approval to install or update the embedded Explorer package. Approve for the same Windows account. Cancelling stops the upgrade before the app is replaced. A build signed with a trusted Windows certificate uses per-user package installation and checks the signed menu before removing the old preview.

## Older packages through 0.11.0

| Package | What it provides | How to update |
| --- | --- | --- |
| **Setup** | Desktop app, CLI, Start menu shortcut, Open with and optional classic Explorer commands for your account | Click the update notice in an installed 0.6.0 or newer copy, or run the latest Setup. |
| **Portable ZIP** | Desktop app and CLI in a folder of your choice | Extract a new copy and run `quarkfold-desktop.exe`. |
| **Explorer preview** | Optional Windows 11 modern context menu with a separate copy of the desktop app | Update the MSIX separately. This unsigned package requires administrator approval. |

## Open an archive by double-clicking

After running Setup, right-click a ZIP and select **Open with → Choose another app → QuarkFold**. Choose **Always** to make QuarkFold the default for ZIP, or **Just once** to try it. Repeat for other extensions you want to change. Setup preserves your current choices.

ZIP, 7Z, RAR, CAB, TAR, QFold, packages such as `.jar` and comic books each have their own icon. A type shows it once it opens with QuarkFold. If you chose QuarkFold in 0.15.1 or earlier, choose it again to replace the older shared icon. Maintainers can redraw the small sizes and replace the large pictures with [make.py](../../tools/icons/make.py).

Windows looks at the last suffix. A file ending in `.tar.gz` shares the Open with list for `.gz`. QuarkFold supports the compressed TAR archive. A standalone gzip stream needs a different reader. Consider **Just once** if you use both.

## Create or extract from Explorer

Select one or more files or folders and choose **QuarkFold → Create archive**. To extract, select one or more supported archives and choose **QuarkFold → Extract archive**. Both commands open a dialog so you can review the operation and destination.

**QuarkFold → Extract here** starts at once and puts the files next to each archive. If an archive holds a single file or folder, that item goes there. If it holds several, they go into a new folder named after the archive. A name that is taken gets a number, such as `photos (2)`. Nothing is overwritten or merged. A small window shows the progress and closes by itself. It stays open if something went wrong.

| Symptom | What to check |
| --- | --- |
| QuarkFold is missing from the first Windows 11 menu | Use **Show more options** or Shift + right-click for the classic menu. The optional preview can appear under **App extensions**. |
| No classic menu entry | Run Setup again and enable Explorer actions. A portable copy alone does not register them. |
| Double-click still opens another application | Use **Open with** and choose **Always** for that extension. Menu actions and file defaults are independent. |
| Extract archive and Extract here are missing | Every selected item must be a supported archive. |
| A large selection fails to open | Select the items inside QuarkFold and use **Add** to avoid Windows command-line length limits. |
| The menu opens an older version | Check the title bar. The optional Windows 11 preview contains its own executable. Update it separately or use the classic menu. |

## Updates and removal

The app checks GitHub at startup. The bottom-right button changes when a newer stable release is available. Click to download. The installed app checks the size, SHA-256 digest and QuarkFold update signature before starting Setup. Finish your jobs and close other QuarkFold windows and CLI processes first.

The update signature is specific to QuarkFold. Windows may still report an unknown publisher. See [update verification](UPDATES.md) for details.

Remove the main installation in **Settings → Apps → Installed apps**. For older standalone packages, see the [Windows 11 preview instructions](../../GUIDE.md#install-on-windows).

## For maintainers

[Build instructions](../../README.md#development) · [Installer source](setup.nsi) · [Open with registration](associations.nsh) · [Explorer extension](explorer/command.cpp) · [Signing and update tests](UPDATES.md)

The [installer integration test](test-install.ps1) upgrades a pinned predecessor, checks the installed payload and registry entries, switches classic menus off and on, then uninstalls. On Windows 11 clients it also checks the registered package and bundled desktop through reinstall and removal. Windows Server runners exercise only the classic menu. Run in a disposable GitHub Actions profile.

### Windows publisher signing

Use PowerShell 7, the Windows SDK signing tools, NSIS and a trusted code-signing certificate in the build account's personal certificate store. Keep the private key in its provider. Set `QF_WINDOWS_THUMBPRINT` to the chosen certificate's 40-digit hexadecimal thumbprint in the release job.

```powershell
./packaging/windows/test-signing.ps1
./packaging/windows/build.ps1 -SigningThumbprint $env:QF_WINDOWS_THUMBPRINT
```

The first command builds disposable MSIX and Setup fixtures and checks that a signing failure stops NSIS. It never installs or signs a file. Use `-MakeNSIS` to point to a portable compiler when necessary.

The build requires a trusted certificate with the Code Signing usage and private key. It signs and verifies both apps, the Explorer DLL, MSIX, embedded uninstaller and final Setup using SHA-256 and RFC 3161 timestamps. An explicitly empty or invalid thumbprint stops the build. Omitting the parameter selects the existing unsigned development path. Discard all outputs from a failed build. Apply the [separate updater signature](UPDATES.md) to the final installer after Authenticode signing.

The [signed MSIX publisher](https://learn.microsoft.com/en-us/windows/msix/package/sign-app-package-using-signtool) comes from the certificate subject. Windows derives the [family name](https://learn.microsoft.com/en-us/windows/win32/api/appmodel/nf-appmodel-packagefamilynamefromid) for `La2o.QuarkFold.Explorer`. Preserve this subject on renewal. A changed publisher needs a separate migration plan. The [unsigned preview](https://learn.microsoft.com/en-us/windows/msix/package/unsigned-package) retains its original name and unsigned publisher marker.

Before shipping the first signed build, test it on a clean Windows 11 account and an account with the unsigned preview. Check that the signed family registers without a request for elevation, the preview disappears, the menu opens the expected desktop version and the classic menu has no duplicate. Repeat with an active preview job and retry after closing it. Verify signed upgrades and uninstall. An untrusted package must stop the upgrade without replacing the app or removing the preview.
