# Security policy

**Found a security issue?** [Report it privately](https://github.com/La2o/QuarkFold/security/advisories/new). Please don't open a public issue or discussion for it.

## What to include

- The QuarkFold version, your operating system and whether you used the desktop app or the CLI
- The steps or command that show the problem, and what an attacker could do with it
- A small archive that triggers it, if you can share one

Leave out passwords, personal paths and private files.

Please check the [latest release](https://github.com/La2o/QuarkFold/releases/latest) first. The problem may already be fixed there.

## What to report

- An archive that writes outside the chosen folder, or that restores links nobody asked for
- A crash, a hang or excessive memory use when opening an untrusted archive
- Encrypted contents, file names or passwords that can be read without the password
- Damaged data that is restored without an error
- An update or installer that is accepted although its signature or checksum is wrong

## Known limits

- The checksums in a QFold archive detect damage. They [do not authenticate a sender](QFOLD-V6.md).
- The [v7 research format](QFOLD-V7.md) is a local experiment. Its native decoder is not meant for untrusted files.
- Passwords that you save with "Remember on this PC" are in the Windows Credential Manager. Windows protects them from other accounts, but any program that runs under your account can read them.
- Current Windows installers are not signed with a Windows certificate. Compare your download with the [SHA-256 checksums](https://github.com/La2o/QuarkFold/releases/latest/download/SHA256SUMS.txt).
