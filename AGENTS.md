# Working on QuarkFold

Read [ROADMAP.md](ROADMAP.md) for current priorities and [CONTRIBUTING.md](CONTRIBUTING.md) for build and test commands. Keep changes focused and record completed checks and remaining limitations in the roadmap.

## Primary goal

Make stable QFold the strongest all-around archiver on real workloads. Use the [competition plan](ROADMAP.md#primary-goal) to pick the next measurable loss. Track each preset separately and compare with the best competing result for each metric. Protect data integrity, compatibility and honest reporting throughout.

## Archive compatibility and safety

- The stable writer is QFold v6. Keep v1–v6 readable. Preserve the fixed samples in `crates/engine/tests/fixtures/qfold`. Run `python -B scripts/qfold_compat.py` after building the release CLI. Use its optional reader arguments when earlier binaries are available.
- Keep v7 in the research example. Never pass untrusted input to the native lab decoder or accept verification keys supplied by an archive.
- Put shared file operations in `crates/engine`. Check paths, size limits, links and cancellation before writing. Stage output and publish only after successful verification. Preserve Windows download warnings and keep link restoration opt-in.
- Test successful restores byte for byte. Include failures that must leave no partial destination. Run the affected [mutation tests](fuzz/README.md) for parser changes.

## Measurements and releases

- Compare the same inputs with explicit versions, presets and worker limits. Keep warmups separate, rotate order and report medians, peak memory, archive bytes and regressions. Distinguish creation, verification, extraction and space saved per second.
- Check desktop changes at minimum window size in both themes. Refresh screenshots with real results when the interface changes.
- Keep datasets, personal paths, private research, signing material and generated installers out of commits. Review the staged diff. Preserve attribution, licensing and contributor terms unless the owner explicitly requests a change.
- Treat publishing and installation as separate from development. Install only published releases. Check the platform workflows, signed updater metadata, checksums and compatibility before announcing a release.
