# Desktop release rehearsal

[Run the check](https://github.com/La2o/QuarkFold/actions/workflows/release-check.yml) · [Workflow](../.github/workflows/release-check.yml) · [Windows updater](windows/UPDATES.md) · [Linux AppImage](linux/README.md) · [Android preview](../android/README.md)

**This is a manual dry run.** It has read-only repository access. It creates temporary GitHub Actions artifacts and has no access to release signing profiles. Publishing requires a separate maintainer decision.

## Run and inspect

Select **Desktop release check → Run workflow** on the branch or existing release tag to inspect. The optional expected tag must equal `v` plus the numeric workspace version. A tag selected as the workflow ref must also match. For example, on the 0.15.1 development branch run

```sh
gh workflow run release-check.yml --ref main -f expected_tag=v0.15.1
```

Record the run ID and full commit SHA. Check the **review** job summary for that SHA and the candidate hashes. Use the combined `unsigned-review-<commit-sha>` artifact within seven days. In a new directory on Linux, run

```sh
gh run download "$RUN_ID" --name "unsigned-review-$COMMIT_SHA" --dir review
cd review
sha256sum -c SHA256SUMS.txt
chmod +x QuarkFold-x86_64.AppImage
```

| Check | What a green run covers |
| --- | --- |
| Inputs | Desktop, Android and Zarr engine versions, third-party package versions and source checksums, Linux runtime license and the pinned 0.9.0 notices |
| All three hosts | Locked release tests, portable archive unpacking, file hashes, CLI version, legacy reads, v6 creation, extraction, selection, checkpoint and edit tests |
| Windows x64 | Setup, pinned upgrade, Explorer commands, opt-out, uninstall, MSIX version and embedded desktop, portable ZIP |
| Linux x64 | Tarball and AppImage. The AppImage CLI creates, tests and restores a file with the extraction fallback |
| Apple silicon | Tarball, arm64 executables and local code-signature validation |
| Review | Exact seven-file desktop candidate set plus checksums |

If the dependency inventories or runtime license changed, review the new notices and update the [pinned inputs](release_check.py) and baseline checkout together. A successful comparison only establishes that the recorded dependency identities match. Check attribution for newly bundled files separately.

## Maintainer approval

1. Match the candidate commit to the intended stable tag, review the regular build and compatibility checks, and examine the release notes. Check the [roadmap](../ROADMAP.md) for outstanding release blockers.
2. Keep signing material on the designated signing machines. Apply any platform signatures to final files, follow the [Windows updater signing and verification steps](windows/UPDATES.md), and test the final installer. The Explorer preview has its own packaging requirements. Apple ad hoc verification does not establish Developer ID signing or notarization.
3. Prepare and test the separately signed Android preview upgrade, the [relink sources](../RELINK.md) and any benchmark bundle. Verify license and credit files. Regenerate the complete release checksum manifest after signing and adding assets. The rehearsal manifest covers only the unsigned desktop candidates.
4. Have the maintainer approve the exact tag, commit, notes and final asset hashes before publishing. Check the public downloads, updater signature and digest after publication. On Windows 11 check automatic registration of the embedded menu package and preservation of the classic menu setting.
