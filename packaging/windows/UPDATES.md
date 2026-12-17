# Windows in-app releases

The desktop checks the latest stable release on GitHub without opening a dialog. Only a user click in the standard Windows x64 installation authorizes setup. The app verifies the signed version and checksum, downloads the installer, checks its size and digest, then checks the saved file again before starting setup. Setup waits for the requesting process to exit and checks both binaries before replacing them. A normal silent install without the update flag does not reopen the app.

## Publishing

1. Build the final x64 installer from the release commit. Apply any Windows Authenticode signature before continuing. Use the exact asset name `QuarkFold-Windows-x64-Setup.exe`.
2. Under the existing signing profile, run the following in PowerShell 7 with the release version and final path.

   ```powershell
   ./packaging/windows/sign-update.ps1 -Installer ./QuarkFold-Windows-x64-Setup.exe -Version 0.8.0
   $env:QF_TEST_INSTALLER = (Resolve-Path ./QuarkFold-Windows-x64-Setup.exe).Path
   cargo test --locked --release -p quarkfold-desktop verify_local_release -- --ignored
   ```

3. Include the installer and its adjacent `.exe.sig` file in the checksum manifest and GitHub release. Use the matching stable tag, such as `v0.6.0`. Publish after checking all assets. A missing signature or GitHub SHA-256 digest leaves the manual release link available. A failed signature or checksum stops installation.
4. Test the public download using `cargo test --locked --release -p quarkfold-desktop verify_published_download -- --ignored`. This checks the current version without installing it.

## Checking a release upgrade

Before publication, run `cargo test --locked -p quarkfold-desktop validate_previous_update -- --ignored` on Windows. This exercises the public 0.6.0 download, requires its pinned checksum and signature and checks that the automatic path rejects an older version. The Windows CI job separately installs the pinned release into a clean runner profile, passes the requesting PID to the candidate setup and checks relaunch, installed files, classic menu preferences and removal.

After publication, start an installed 0.6.0 desktop in a fresh test profile. Confirm that startup presents the new version without a dialog. Cancel one download and check that 0.6.0 is unchanged. Retry, let the app restart and compare the installed executables with that release's portable package. Check the version in the title bar and verify the classic menu setting. On Windows 11, verify the required Explorer package upgrade and matching executable. Test declining elevation with the previous app still installed.

## Key continuity

The private key is protected by Windows DPAPI for the signing account under `%LOCALAPPDATA%\QuarkFold\Signing`. Keep that Windows profile and its recovery material backed up securely. Never publish the private key or include it in artifacts. The public point in `updates-p256.hex` is compiled into the application. The initialization switch is for initial provisioning only and refuses to overwrite existing material. Key rotation needs a transition release signed by the old key. Losing the key requires a manual upgrade.

The 64-byte signature uses ECDSA P-256 with SHA-256 and fixed-width big-endian r and s. The ASCII message is `QuarkFold Windows x64 v{version}\n{lowercase_sha256}\n`, with LF for each newline. This application signature does not establish Windows publisher identity. Starting in 0.11.1, Setup embeds the Explorer MSIX, pins its SHA-256 and verifies registration before replacing the app. Windows administrator approval remains necessary for the unsigned package.
