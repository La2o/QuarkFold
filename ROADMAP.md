# QuarkFold roadmap

**QuarkFold 0.16.0** uses indexed v6 for all new QFold archives and retains the old readers. Balanced remains the default. Keep this checklist in execution order. Record evidence and open targets after each pass. A completed investigation can still have an unmet performance goal.

## Primary goal

**Make stable QFold beat competing archivers on real workloads.** Rank each preset by archive bytes, creation and full extraction MiB/s, peak memory and MiB saved per second. Show verification separately. Keep every loss visible. A Small size win and a Balanced speed win are two different outcomes.

1. Match user intent first. Compare Fast with fast settings, Balanced with normal settings and Small with size-focused settings. Use 7-Zip LZMA2 levels 3, 5 and 9 respectively. Include RAR, TAR.Zst, TAR.LZ4, PPMd and XZ where supported. Keep unmatched settings in separate reference tables. Measure one thread and eight threads where supported. Track actual settings and versions.
2. Use public corpora and a representative mixed backup capped at 1 GiB on RAM storage for routine trials. Report generated stress tests separately. Recheck the most expensive losses first.
3. Require byte-exact restores and old-reader compatibility. For speed changes require unchanged archive bytes. For size changes report creation, extraction and memory costs. Repeat small or noisy timing leads on independent hardware before claiming them.
4. Promote changes to the stable writer only after the broader checks pass. Keep v7 in the lab until it clears the existing gates.

## Open work

Everything still open is listed here in execution order. Older sections keep the measurements behind each point.

### 1. Faster restores from Small archives

- [ ] Speed up PPMd decoding further without changing any archive. It accounted for about 91% of combined isolated verification CPU time on two public corpora. A [faster symbol search](benchmarks/ppmd-search/README.md) took off 6.5%, but only 2 to 4% on text and source. Keep the exact end-of-stream checks, the archive size and the memory limits. Repeat it on Intel and ARM processors.
- [ ] Decide on the automatic memory target for opening archives. With 256 MiB instead of 128 MiB, eight Small archives [opened 18% faster](benchmarks/ppmd-search/README.md#opening-whole-archives) and the highest peak rose from 116 to 192 MiB.
- [ ] Close the remaining extraction gap at one thread, at lower memory budgets and on smaller collections. Repeat Balanced controls to check for small slowdowns.
- [ ] Open single files from shared blocks faster. [In the backup a typical file took 113 instead of 14 milliseconds](benchmarks/shared-blocks/README.md#opening).
- [ ] Reduce the memory needed to retain potential patch sources. Verify selective and password-protected restoration after any change.

### 2. Balanced against 7-Zip Normal

- [ ] Decide whether to merge the [second search for Balanced blocks](https://github.com/La2o/QuarkFold/blob/perf/balanced-020/benchmarks/balanced-20/README.md). It makes 15 test sets 2.25% smaller, but takes 24% longer to create them.
- [ ] Decide whether to add a kind of block that is compressed against all of the preceding 32 MiB. In a trial on top of the second search it would shrink Balanced archives of four program folders by another 11.85%. Versions up to 0.15.1 could not open them, and the restore speed is not measured.
- [ ] [Freeze the next Balanced comparison](benchmarks/why-7zip/README.md#implementation-plan). Rerun the 350-file backup and 127-file mix against both 7-Zip Normal orders with fixed timestamps, permissions and recorded filters. Reserve a second collection for validation. Target the first 1,380,255 bytes of the remaining 11,749,552-byte gap without losing extraction speed.
- [ ] Test a cheaper way to recognize long decimals. A wider search saved 1,076,512 bytes in a trial but cost about 12% in creation time.

### 3. Small against 7-Zip Ultra

- [ ] Repeat the mixed backup comparison with the current Small writer. All results against Ultra predate shared blocks. Include RAR, PPMd and single-thread extraction.
- [ ] Beat 7-Zip Ultra on size and one-CPU extraction in the **same** preset. Keep the zero-overhead size policy.
- [ ] Target PPMd-heavy video, CSV and source data. Compare alternative frame boundaries and fast candidates against the full encoded size before accepting a switch. Recheck standalone Office, PDF and manuals folders, where Balanced beat Small for size.
- [ ] Repeat Small creation times on the public corpora and sensor data. Compare the time spent evaluating candidates with the bytes each candidate saves. Keep losses against faster presets visible.

### 4. Memory and creation speed

- [ ] Reduce the 5.1% rise in backup creation memory and 4.2% loss in single-CPU creation throughput on the 127-file mix. Measure the structured text search and video window separately. Keep the 16.2% reduction in backup extraction memory.
- [ ] Reduce the extra memory used during creation and single-worker restore. Measure the lazy binary search separately from reordered ZIPs and test lower-cost binary searches. Keep the size gains on Silesia and the backup, and keep Canterbury from growing.
- [ ] Recheck Balanced creation on the backup and Notes with the [new queue](benchmarks/shared-blocks/README.md#balanced-creation). Check single-worker CSV extraction and keep the frame size check.
- [ ] Reduce the serial creation peak of Small, and creation memory on high-entropy data without changing the default format.

### 5. Confirm on other hardware

- [ ] Repeat the comparisons on a quiet eight-core host, a second CPU and a second drive. Existing-archive and immediately-after-creation results differ. Track one-worker and eight-worker cases separately. Include small files, standalone ZIP memory, large multi-frame jobs and PPMd extraction of identical archives. Avoid promoting small timing leads until repeated.
- [ ] Use the [1 GiB runner](benchmarks/v6-real/low_write.py) for routine comparisons. Keep repeated output on RAM storage. Separate metadata costs from writing file data and check the results on native Windows storage before generalizing from WSL.
- [ ] Repeat four-CPU Silesia restores on Windows with the same two archives to separate reader cost from input layout.
- [ ] Investigate variability on the original private table collection when storage permits. Measure decoding, file writes and metadata separately on independent table collections. Recheck the slower individual categories, especially documents and media.
- [ ] Test real backups on additional filesystems. Keep archive links and special entries outside the supported subset disabled.
- [ ] Limit the steps of moved recipes for a whole archive, not only for each entry. A forged archive with ten full entries needed 323 MiB in an edit.

### 6. App and platforms

- [ ] Validate Windows signing and the MSIX migration with a trusted certificate and an actual declined prompt.
- [x] Translate engine errors, job history and status texts in the app. They stay English in the engine and are translated when shown.
- [ ] Texts of the system and the format libraries stay in English below a translated sentence, and some have no such sentence. Review the translations and the Arabic mixed-script layout with native speakers and add full bidirectional layout support.
- [ ] Run the [live in-app update check](packaging/windows/UPDATES.md) with the next release.
- [ ] Repeat large-file and low-storage tests on a physical ARM64 phone. Test interruptions with cloud document providers before promoting the Android preview. A provider can leave empty or partial files. Interrupted jobs must be restarted.
- [ ] Check the mounted AppImage and desktop graphics on a native second distribution, and physical monitor transitions on a multi-display system.
- [x] Say in the app that removing or renaming entries of a v6 archive needs no space to unpack it, in all five languages. The editor now warns only when saving packs the whole archive again.
- [x] [Extend the faster edits to added files and password-protected archives](GUIDE.md#add-remove-or-rename-entries). Unchanged blocks are copied, a file equal to one in the archive is stored as a reference, and protected v6 edits write no unpacked files to temporary storage. The format did not change and 0.15.1 restores the results.

### 7. v7 research

Keep v7 in the lab until all of these pass, and the stable format independent of lab benchmark wins.

- [ ] Repeat the 10% throughput gate with no per-file growth on an independent CPU, repeat full creation end to end, reduce the cost of initial compression and expand past Silesia. Check all supported platforms, old reads, malformed input rejection and byte-exact restores. Keep the stable v6 writer until the reader and integration gates below also pass.
- [ ] Replace or independently validate the native entropy decoder for bounded, portable use with untrusted input. Restrict it to trusted local trials until then. Require independent malformed-input tests and portable builds. Integrate the portable indexed bundle with a bounded Compact reader and run cross-platform compatibility tests.
- [ ] Evaluate bounded cross-file reuse for indexed bundles. Measure how much repeated content exact whole-file and block references can recover on a public snapshot set. Count reference and index bytes, memory, random reads and single-member restore cost. Require bounded reference depth, corrupt-reference rejection and full byte comparisons.
- [ ] Establish a repeatable serial lead across CPUs. Profile OSDB’s third frame and inverse sorting separately. Measure the text penalty before adopting a wider symbol list. Recheck the same archive hashes on another CPU.
- [ ] Close the gap to Fast. Profile serial decoding, Mozilla, and text reconstruction and reusable workspaces on Webster. Reduce peak memory on Webster under Linux. Measure isolated creation cost across all groups before selecting a writer.
- [ ] Reduce the v7 recovery gap to standalone v6 on nine of ten real patch targets.

## 0.16.0 · Archive work in the app

- [x] [Ask for the password of an open archive once](GUIDE.md#password-protection) and edit protected archives in the app. The password stays in memory until the archive is left.
- [x] [Edit inside an open `.qfold`, ZIP or 7Z archive](GUIDE.md#change-files-inside-an-archive) with Undo. Taken names need a choice between Replace and Keep both. ZIP archives keep their comment.
- [x] [Update a backup](GUIDE.md#update-a-backup-in-the-app) from the app. New, changed and deleted files are listed before anything is saved, and deleted files stay unless a box is ticked or a file now has the name of their folder.
- [x] [Extract several archives at once](GUIDE.md#extract-several-archives), each into its own new folder, with a report. One failed archive does not stop the others.
- [x] [Preview pictures and text](GUIDE.md#preview-pictures-and-text) without writing to disk, with limits for bytes, pixels and decoded size.
- [x] [Open more file types from an archive](docs/desktop/README.md#open-a-file-inside-an-archive): text tables, notes, more pictures, sound and video, each with a check of its first bytes. Programs, scripts and documents with macros stay blocked. Their message names the type and offers to extract the file. No real player or viewer was started in the tests.
- [x] [Repack an archive](GUIDE.md#repack-in-the-app) to `.qfold` or 7Z and show the real new size before saving. The command line has `repack` for other formats.
- [x] Give each archive type its own icon, offer to skip links in 7Z and RAR, and read unusual ZIP, TAR, 7Z, RAR and LZ4 files correctly or refuse them.
- [x] Show a plain sentence in all five languages above the technical text of common failures. The texts were collected from damaged and locked files with the development build. Chosen options are readable in the light theme, and a test checks their contrast in both themes. Pass 222 desktop tests (four live checks ignored), formatting and Clippy on Windows.
- [x] [Extract here](GUIDE.md#extract-here) from Explorer and the app, for one or several archives. Nothing is overwritten or merged, and links or a folder at fault get a button that helps.
- [x] [Create a separate archive for each item](GUIDE.md#a-separate-archive-for-each-item) as one group in the job list, with one password for all.
- [x] [Move an archive to the Recycle Bin](GUIDE.md#move-the-archive-to-the-recycle-bin-afterwards) after a clean extraction. It stays if anything is missing or Windows would delete it for good. The tests use a stand-in for the bin.
- [x] [Read the names of old ZIP, TAR and RAR 4 archives](GUIDE.md#names-in-old-archives) in their own alphabet, with other readings to choose from. The command line has `--names`.
- [x] [Go back and forward](docs/desktop/README.md#use-the-keyboard-and-mouse-buttons) between folders and archives, and use the list with the keyboard.
- [x] [Try passwords that worked before](GUIDE.md#password-protection) before asking, and save them on this PC if a box is ticked. The tests use a stand-in for the Windows password store.
- [x] [Extract only the selected files](docs/desktop/README.md#restore-selected-files) from ZIP, 7Z, RAR, TAR and CAB as well. Before, only indexed QFold could.
- [ ] Try all of this by hand in the running app, plain and with a password. The windows were only tested and drawn off screen.
- [ ] Decide on one name for the folder of an extraction. Extract here makes `photos`, the other windows suggest `photos - extracted`.
- [ ] Refresh the folder tree screenshots, which show the old address row.
- [ ] Show that a wrong password is possible when a protected ZIP with the older encryption cannot be unpacked. About one wrong password in 256 passes the first check, and the app then only says that the data is damaged.
- [ ] Other failures still show only the technical text. Disk full was not reproduced with a real full drive.

## 0.16.0 · Faster CAB and TAR.BZ2 reading

- [x] Decode each CAB folder once. Before, every file started its folder again. A 212 MB cabinet of 12 files now needs 2.1 billion processor cycles to verify with MSZIP (13.1 before, 7-Zip 3.5) and 2.5 with LZX (15.6 before, 7-Zip 1.6).
- [x] Read TAR.BZ2 on all allowed threads. Verifying the same files at eight threads took 2.0 seconds instead of 5.4 on a busy PC. A damaged file or an unexpected block mark goes to the one-thread reader, so bytes and errors are unchanged. Files of very short streams or very long blocks, such as zeros, gain little. Streams of 512 bytes need up to half more processor work. A memory target limits the threads.
- [ ] Close the LZX gap to 7-Zip. Two small changes to the decoder in ms-compress gave no clear gain.
- [ ] Reduce the processor work of TAR.BZ2. It stays above 7-Zip because the block decoder is unchanged.

## 0.16.0 · Faster and more complete RAR reading

- [x] [Decode RAR 5 with a new decoder on several threads](vendor/rar-reader/README.md#changes-in-quarkfold). On Silesia, testing takes 1.5 instead of 3.8 billion CPU cycles at one thread, where 7-Zip 26 takes 1.7 and UnRAR 7.30 takes 2.9. At eight threads, testing large archives takes up to 7% more cycles than 7-Zip.
- [x] Restore the dates of files and folders, open RAR 5 archives with a password, and read sets of several parts. Compare every restored byte. The new decoder agreed with the ported one on 178,000 damaged streams.
- [x] Read only the selected file from an archive that is not solid.
- [ ] Read solid RAR 4 archives beyond their first file, and RAR 4 passwords. The only solid RAR 4 archives at hand are encrypted, so there was nothing to check a decoder against.
- [ ] Time the extraction of many small files at one thread on a quiet PC. Runs on a busy one disagreed about whether 7-Zip is faster.
- [ ] Check RAR dates around a change of clocks and on Unix, and the decoder on ARM.

## 0.16.0 · Edits in place and updated backups

- [x] [Change an archive under its own name](GUIDE.md#add-remove-or-rename-entries) from the command line. The new archive is verified before it takes the name, and the previous one keeps a second name. Tests cancel at every step, change the archive meanwhile, keep it open in another program and make the swap fail with and without hard links.
- [x] [Update a v6 backup from its folder](GUIDE.md#update-a-backup). Compare the result with a new archive of the same folder and check that blocks without changed files are copied.
- [x] [Offer both in the app](GUIDE.md#change-files-inside-an-archive).
- [ ] Test the swap on a real FAT drive and after a power loss. Copy other access rights on Windows, where an edit in place refuses such archives now.

## 0.16.0 · Stronger recovery records

- [x] Write version 2 of the `.qfr` file. With records of 3–4% or 10–11%, it restores a damaged stretch of 2.5% or 9%, separate spots up to a limit for each group, a missing end and damage in the records themselves. Version 1 could fail on 20 bytes across a chunk border. Old files still repair.
- [x] Refuse to bring back an archive from before an edit, warn if an edit cannot be ruled out, and write no copy if nothing is damaged. Damaged stretches, cuts and 300 to 1,000 scattered spots in a 1.3 GiB file were restored byte for byte on Windows.
- [x] [Offer repair data in the app](GUIDE.md#add-repair-data-to-an-archive) for a new archive, in two amounts, and make it again after each change. A failed test or extraction leads to the check and to a repaired copy that is tested. The command line has `create --repair-data`.
- [ ] Use one term. New texts say repair data and repair file, older ones say recovery records.
- [ ] Damage in a ZIP index that the test accepts, such as a changed date, looks like an edit and is refused.
- [ ] Try a drive with real bad sectors. Unreadable places were only simulated.

## 0.16.0 · Smaller ZIP and GZ

- [x] Write Deflate with [an encoder of our own](vendor/qf-deflate/README.md) for ZIP, GZ and TAR.GZ, also in edits and conversions. Large files and the TAR stream are cut into pieces for all threads. The bytes do not depend on the number of threads.
- [x] Compare ZIP on 15 test sets with 7-Zip 26 at the same preset, Fast with level 1, Balanced with level 5 and Small with level 9. No archive was larger. Without names and times, which 7-Zip stores with more detail, the compressed data was larger once, by 0.001% with Small.
- [x] Measure CPU cycles with 8 threads on 12 of these sets. Balanced used between 27% less and 14% more than level 5, and less on nine. Small used 25 to 44% of level 9 on six sets.
- [x] Open the archives with 7-Zip, Windows Explorer, PowerShell, the tar of Windows and Python, and compare all bytes. Include a file above 4 GiB, password protection and Arabic names. The tar of Windows cannot read those names from the ZIP archives of other programs either.
- [ ] Make Balanced faster than level 5 on folders with thousands of small files, where both take about the same time. Part of it is the check for changed sources, which uses one thread.
- [ ] All presets use more CPU and memory than the previous encoder, about 16 to 20 MiB for each thread with Balanced and Small.
- [ ] Random data with only two different bytes is still up to 5% larger than with 7-Zip.
- [ ] Read archives with the decoder of the same crate. Only tests use it so far.

## 0.16.0 · Less memory for Balanced

- [x] Give buffers back as soon as a block is done with them, share one output buffer and drop earlier blocks after matching. With eight threads, creating the 15 sets peaks up to 22 MiB lower. Canterbury fell from 74 to 55 MiB, Source from 94 to 72 and the backup from 121 to 115, and Photos stayed level. The archives are byte for byte the same.
- [ ] Time it on a quiet PC. On a busy one the processor work differed by no more than the noise.

## 0.16.0 · Damaged and forged archives

- [x] Extend the [mutation tests](fuzz/README.md) to file recipes, patches, the header of protected archives, LZMA and PPMd blocks and whole archives. All readers and two edits must agree on each damaged archive. With 14 checks removed one at a time, the default run noticed every one. The daily campaign passed on Windows, its parser part also on Linux. No fault was found in the released program.
- [x] Stop an edit early at a forged recipe with too many steps. Eight million steps took 493 MiB, now 67 MiB. 21 edited archives stayed byte for byte the same.

## 0.16.0 · Faster edits

- [x] [Remove and rename entries without a full rebuild](benchmarks/fast-remove/README.md). Blocks that stay the same are copied in their compressed form. Removing one file from six Balanced archives takes 1.6 instead of 11.0 seconds together, and from six Small archives 6.4 instead of 69.6 seconds. The new archive is still verified before it is saved. The format did not change.
- [x] Restore 128 edited archives of 15 test sets byte for byte with 0.15.1. Pass all 509 workspace and research tests that run on this PC (ten ignored), Clippy, formatting and the compatibility script with 0.4.0 and 0.5.0. Not measured on other processors.

## 0.16.0 · A smaller, faster Small

- [x] [Let similar files share a Small block](benchmarks/shared-blocks/README.md#what-changed). Below 1 GiB, files from 64 KiB to 4 MiB also move next to earlier ones with similar content. The 15 test sets are 1.83% smaller together, and none grew. A single file can take longer to open, because its whole block of up to 4 MiB has to be decoded. In the backup a typical file took 113 instead of 14 milliseconds.
- [x] [Stop Small's losing models early](benchmarks/shared-blocks/README.md#what-changed). LZMA and PPMd give up on a block once they can no longer win. Photos and sampled byte groupings now get a full search.
- [x] [Keep workers busy behind a slow block](benchmarks/shared-blocks/README.md#what-changed). Finished blocks now wait without their buffers, for Balanced as well. Creating the 15 sets takes 28 to 31% less time with Small in all. Balanced is about as fast as before.
- [x] [Restore a selection in the order of its data](benchmarks/shared-blocks/README.md#opening) and decode up to four independent Small blocks of it together. Copies within a single block no longer decode it again. With new archives and the new reader, four of five folders from Small archives opened 35 to 46% faster, and one took 10% longer. With 0.15.1 as the reader, one of the five took almost twice as long.
- [x] Keep Balanced and Fast archives byte for byte the same as in 0.15.1. The [second search for Balanced blocks](https://github.com/La2o/QuarkFold/blob/perf/balanced-020/benchmarks/balanced-20/README.md) stays on its own branch.
- [x] [Measure missed compression choices in Balanced blocks](https://github.com/La2o/QuarkFold/blob/perf/balanced-020/benchmarks/balanced-20/README.md) on the study branch. A better transform or a deeper search existed for up to 4.28% of an archive, mostly other byte groupings. Text and tables had almost none. File orders, larger blocks and a larger match tree were tested separately. No order won consistently, and the other two needed too much memory for their savings.
- [x] Pass all 501 workspace and research tests that run on this PC (ten ignored), Clippy, formatting and the compatibility script with 0.4.0 and 0.5.0. Restore all 15 Small archives byte for byte with 0.15.1 and 0.5.0. The format did not change. The tests also [passed on GitHub](https://github.com/La2o/QuarkFold/actions/runs/52220522807) for Windows, Ubuntu and macOS, together with the Zarr checks.

## 0.15.1 · Open documents from the folder browser

- [x] [Open local documents](docs/desktop/README.md#open-a-local-document) in the system's default app. On Windows the development build opened a PDF from Downloads. The desktop tests cover a folder containing just one PDF, selection across rows, unsupported files and opening an archive member in both themes at minimum size. The local file stays in place. Archive members still use temporary copies.

## 0.15.0 · Open files from archives and improve Balanced

- [x] [Study 7-Zip Normal and QFold Balanced on Silesia](benchmarks/why-7zip/README.md). The fast parser cost 7-Zip 3,907,181 bytes with BT4 held constant. Sorting changed nothing on that corpus. Linux execute bits changed automatic filter selection. All 79 archive restores and 408 candidate payload checks passed. The frame study estimates possible savings only.
- [x] [Retest v6 Balanced](benchmarks/balanced-18/README.md) against the previous build, type-sorted 7-Zip and other settings on ten duplicate-free datasets. Compare numeric transforms with whole patches, refine video and structured text searches and reuse read buffers. The backup gap fell from 9.48% to 8.51%. All 738 local restores matched. Keep tracking throughput and memory separately.
- [x] [Open a selected document or image](docs/desktop/README.md#open-a-file-inside-an-archive) in the system default app. Limit it to 64 MiB, preserve download warnings and confirm protected files. Test simulated launches in both themes and check the Windows file associations. A real viewer session still needs a manual check.
- [x] [Rerun Balanced without exact duplicate files](benchmarks/unique-v6/README.md). Hash all 751 files across ten datasets. Include creation, full extraction, archive bytes, space saved per second and peak memory. Compare against 15 other settings on nine cases and a smaller set on the two largest inputs. Repeat the close single-CPU races in isolation. Only CSV beat type-sorted 7-Zip Normal on size. All 738 local restores passed, and independent Windows and Ubuntu tests confirmed the Silesia size saving.
- [x] Refine text and executable searches, reuse buffers, skip redundant work for unique small file lengths and streamline fixed-width transforms. Keep stable v6. The mixed sample and Silesia shrank and the other eight datasets stayed the same size. Check both reader generations with full and selected restores and truncated input.
- [x] [Close the measured size gap on the 934-file backup](benchmarks/balanced-16/README.md) at one and eight workers. Reuse ZIP overlap in the v6 window, compare a second short-match search and narrow the decimal search. Save 15.53–15.59 MB against the preceding development writer. Silesia shrank by 176,316 bytes and Canterbury stayed the same size at both worker limits.
- [x] Recheck creation, immediate extraction and fixed-archive restores separately. On identical archive bytes, the eight-worker reader used less memory and took about 3–4% less time on this machine. Keep the one-worker tradeoffs visible. Run Windows and Linux engine tests, both reader generations, fixtures, malformed-input checks and the v7 research tests.
- [x] [Rerun Balanced at one and eight workers](benchmarks/paired-015/RESULTS.md) on a reconstructed 934-file backup in RAM. Save 2.56 MB at each worker limit using the existing v6 streams. Neither public corpus grew. Cross-restore both generations, including selective and checkpointed archives. Measure type-sorted 7-Zip 26.06 and [RAR 7.23](benchmarks/presets/rar/README.md) separately.
- [x] Scan additional ZIP member pairs without expanding the 128 MiB budget. Check real bytes before making a reference. The [two-pair stress case](benchmarks/paired-015/bundles.py) dropped from 47.28 MB to 31.62 MB. Only one pair qualified on the separate mixed development sample.
- [x] Reuse buffers for transform trials and unshared Small input where possible. Read literals directly for large queued and selected patches. Roll back the serial version after it increased peak memory by about 6 MiB. Keep the earlier history recycling behavior there.
- [x] [Run independent Windows and Linux comparisons](benchmarks/paired-015/README.md) with the published CLI. Separate verification, cached filesystem restores and Linux RAM output. Hosted runners offered one or four logical CPUs.
- [x] Reject [forced Zstandard splitting](benchmarks/presets/split/README.md) and a shallower search with public size regressions. Measure [video and binary reuse](benchmarks/presets/media/README.md) and profile [Small extraction](benchmarks/presets/ppmd/README.md). The timing evidence is mixed.
- [x] Speed up the isolated [v7 pair encoder](benchmarks/presets/pairs/README.md) by 2.05–2.51× on three accepted prefixes with identical payloads and lower encoding RSS. Both implementations declined Mozilla. No v7 default or full-pipeline speed claim.
- [x] Extend [reader mutation and rollback checks](fuzz/README.md). Exercise six additional readers and enforce byte limits across 15 formats. Run 365 Windows workspace tests, 115 follow-up engine tests and 275 focused Linux tests including the v7 research example. Check the release CLI against old fixtures on both platforms. On Linux run 100,000 parser cases per generated target and two batches of 256 mutations per additional reader.
- [x] Add 111 desktop strings per translated language, reaching 455 entries each. Mirror Arabic controls while keeping filenames, paths and numbers intact. Check [both themes](docs/desktop/README.md#navigate-quarkfold) at 830 × 480.
- [x] The [Windows, Ubuntu and Zarr checks](https://github.com/La2o/QuarkFold/actions/runs/51386129292) passed for the candidate engine and application. GitHub could not allocate the native Apple silicon runner. The [fallback](https://github.com/La2o/QuarkFold/actions/runs/51388373690) verified the ARM64 binaries and ran tests on Intel macOS. Native ARM64 execution remains unverified.
- [x] Prepare [Windows signing and preview migration](packaging/windows/README.md). Build the production-mode Windows app, Explorer package and unsigned Setup in isolation. Pass Explorer command checks, disposable installer tests and rejection of invalid signing credentials. The update signature and unsigned build path remain available.

## 0.14.0 · Balanced and backup tools

- [x] [Compare QFold with type-sorted 7-Zip, TAR + Zstd and ZIP](benchmarks/presets/0140/README.md) on the 934-file backup and two public corpora. Use the same verified runs for the website and GitHub. On the eight-thread backup Balanced created 14.4× and extracted 7.0× as fast as Normal. TAR + Zstd won creation and savings per second. ZIP used the least peak memory.
- [x] Add [cross-folder selection, saved jobs, space breakdown, preset estimates, compact progress, completion summaries, backup comparison and restore preview](docs/desktop/README.md). Test the minimum window in light and dark themes and update the five languages.
- [x] Run 97 active desktop tests on Windows and 183 focused engine tests on Linux. Verify byte-for-byte restores and older archive readers. Run the [codec fuzz checks](https://github.com/La2o/QuarkFold/actions/runs/51345565617) and test the Android preview upgrade from 0.13.0 on the Android 15 x86-64 emulator.
- [x] Limit the deeper search to compressible frames. On the development sample it saved another 4.22 MB at each worker limit. Stream verified literal spans directly during full v6 restore. The [six paired restores](benchmarks/presets/0140/README.md#extracting-existing-backups) of existing archives took 645 vs 650 ms at one thread and 431 vs 449 ms at eight. Immediate restores regressed at both limits. See the [released-version comparison](benchmarks/presets/0140/README.md#comparison-with-0130) for creation, extraction and memory costs.
- [x] [Find and verify shared ZIP content, choose the better direction and group repeated source paths](benchmarks/presets/ordering/README.md). The 934-file backup shrank by 11,513,984 bytes on both worker limits. All 34 standalone size checks held or improved. Stable output remains v6.
- [x] Use existing section references for large shifted members outside reliable rolling reach. Verify full and selective reads, including the 18 MiB out-of-window test, and check older readers against new archives.
- [x] Reduce pressure from queued patches and retained history. Eight-worker peak creation RSS fell from 190.94 to 186.05 MiB. Single-worker extraction immediately after creation fell from 44.32 to 42.69 MiB. Passed 179 Linux tests, including the fixed v1 through v6 samples and 4,096 cases per mutation target. Windows workspace Clippy and release CLI compatibility checks on Windows and Linux passed.
- Earlier checkpoint before the deeper search. Type-sorted 7-Zip led on size by 3.93% at one worker and 3.89% at eight, relative to its archive size. The [AVI and binary diagnosis](benchmarks/presets/diagnosis/README.md) records the remaining difficult cases.

## Previous Balanced pass · source reuse and binary search

- [x] [Compare the updated writer with the previous build and 7-Zip Normal](benchmarks/presets/history/README.md). Added a bounded search for shared source sections and frames, adaptive queue depth and binary match selection. The mixed backup saved 1,690,696 bytes on one worker and 1,690,695 on eight. Updated size gaps to Normal are **2.42%** and **1.88%**. All 34 size comparisons held or improved. A source-only Rust holdout and selective restores passed.
- [x] Recheck extraction from existing archives. Three-rotation backup medians were 647.49 vs 671.18 ms with one worker and 447.38 vs 446.39 ms with eight. The eight-pair repeat measured 416.92 vs 417.80 ms. Restored the fast parser on blocks up to 2 MiB after a short binary regression.
- [x] Run 164 Linux tests, Windows workspace Clippy and release CLI compatibility checks on both platforms. Stable archives remain v6.
- Recovering creation time moved to [open work](#open-work). The backup took 6.4% longer with one worker and 8.9% longer with eight. Silesia took about 35–37% longer.
- Reducing peak RSS moved to [open work](#open-work). Eight-worker creation dropped from 189.41 to 185.96 MiB. Single-worker creation rose from 72.18 to 72.44 MiB. Eight-worker immediate extraction rose from 71.42 to 73.18 MiB.

## Previous Balanced pass · creation and memory

- [x] [Investigate where 7-Zip Normal wins](benchmarks/presets/diagnosis/README.md). Verified 58 archive restores and 24 Zstandard payloads. History mattered on source code. Match selection mattered more on binaries and Silesia. Two AVI files dominated the video result. These are standalone size tests.
- [x] Tested bounded source matching using existing v6 references. The simulated 2 MiB frames had 8,015,872 raw bytes in repeated 4 KiB spans. See the updated results above for two source trees, the full backup, binaries and Silesia.

- [x] [Recheck the 934-file mix, CSV, Notes and Silesia](benchmarks/presets/reuse/README.md) against `1d4f272`. Compare existing backup, Notes and Silesia archives with 7-Zip Normal. A compressed row stream can now win even if the intermediate rows are large. Cache the first decimal trial, speed up eight-byte shuffling and reuse the row output buffer. Keep the existing v6 format.
- [x] Reduce eight-worker backup creation peak from 199.24 to 185.78 MiB. Notes dropped from 99.98 to 77.55 MiB and single-worker Notes creation from 485.84 to 431.36 ms. The backup saved 460,088 bytes at both limits. All 800 frames in the 28 standalone category tests held size or shrank. Silesia stayed byte-identical.
- [x] Pass 302 Windows workspace tests, 167 focused Linux tests and 84 generated checks. Verify selected CSV and Notes restores across both readers. Eight corrupt row-length restores left no output. Installed 0.13.0 read generated tables and fixed decimals in Balanced and Small.
- Recovering creation speed moved to [open work](#open-work). Full backup medians were 2,891.79 vs 2,930.70 ms with one worker and 721.76 vs 685.18 ms with eight. Eight-worker Notes took 68.20 vs 65.24 ms. The ten-pair backup repeat measured 720.66 vs 689.19 ms at eight workers. The [new queue](benchmarks/shared-blocks/README.md#balanced-creation) has since kept workers busy behind slow blocks.
- The gap to 7-Zip Normal moved to [open work](#open-work). On this snapshot it fell from 2.78% to 2.70% on one worker (15,989,901 bytes left) and 2.24% to 2.16% on eight (12,880,860 bytes left). The earlier 2.86% came from a slightly different sample. A wider search saved 1,076,512 bytes in a trial but cost about 12% in creation time.

## Previous Balanced pass · decimal data

- [x] [Compare the existing v6 byte shuffle against the complete Balanced result](benchmarks/presets/decimal/README.md). Keep the original payload on ties and failed trials. Recheck 934 mixed files against 0.13.0 and 7-Zip Normal. Nine of 227 backup frames shrank at both worker limits. Savings were 3,164,971 bytes on one worker and 3,164,972 on eight. Silesia stayed byte-identical.
- [x] Confirm 296 Windows workspace tests, 161 focused Linux tests, previous readers, selected extraction, four failed restores with no partial output and [84 repeat-distance tests](benchmarks/presets/decimal/stress.csv). The early shortcut lost on repeated data and was discarded.
- Earlier creation targets carried forward above. At eight workers, the Notes subset shrank 48.8% but took 72.34 vs 63.20 ms to create and peaked at 99.21 vs 73.11 MiB. Profile the transposition buffer, redundant decimal searches and the number of live output slots. Keep the full frame size comparison. Target the previous 201.17 MiB or less on the current mixed backup, down from 204.03 MiB.
- Earlier gap to Normal on the previous snapshot. At one worker it fell from 3.40% to 2.86% (16,935,646 bytes). At eight it fell from 2.82% to 2.29% (13,642,721 bytes). Recheck timing on another host. The 915-file snapshot below has different contents.

## 0.13.0 · Balanced, Small and folder trees

- [x] [Match presets across QFold, 7-Zip, TAR + Zstd and ZIP](benchmarks/presets/README.md) on the 915-file mixed backup and Silesia. Update comparison graphics, the desktop guide and the interactive download page. Track the gap to 7-Zip Normal separately from Ultra.
- [x] Try short decimal matches with a smaller table, keeping the previous output unless the candidate wins. Balanced saved another 2,470,035 bytes at one worker and 2,470,033 at eight. Silesia stayed the same size.
- [x] Bound the ordinary large-frame restore queue and reuse allocator pages on the reader thread. Eight-worker peak restore memory fell from 91.02 to 70.83 MiB. Six alternating pairs gave 466.83 vs 445.52 ms for existing archives. Immediate restore improved less than 1% on eight workers. Treat small timing differences as inconclusive.
- [x] Add expandable folders to the desktop browser, preserve member identity through sorting and filtering, and check both themes at minimum size. Verify 71 desktop and 125 engine tests on Windows, 117 Linux engine tests, six mutation checks on each platform, old readers and 16 focused selected restores. Two corrupted backups left no output.
- Earlier targets carried forward above. On the 915-file snapshot the gap to **Normal** was 37,036,170 bytes (6.58%), Notes creation took 30.6% longer and eight-worker creation peaked at 189 MiB.
- [x] [Fix the mixed-backup size reversal](benchmarks/presets/small/README.md). Small now compares both frame searches and keeps a longer history on larger jobs. On the 915-file sample it beat Balanced by 33,902,768 bytes. Silesia stayed byte-identical and 3.69% smaller than Ultra.
- [x] Check the optional 8% restore allowance separately. The backup extracted 2.61× as fast as Ultra and was 5.64% larger. Run 240 Windows tests, 161 Linux tests, six mutation checks, prior readers and selected restores in all 14 categories. Two corrupted copies left no partial output.
- The gap to Ultra on the mixed backup moved to [open work](#open-work). It was 23,618,424 bytes, with a serial creation peak of 124.91 MiB. Shared blocks have since made Small smaller and faster to create.
- Rechecking standalone ZIP memory and the previous pre-container extraction target on an independent host moved to [open work](#open-work).

### Earlier container work on 915 files

- [x] [Rerun Balanced on 915 mixed files, 14 folders and Silesia](benchmarks/v6-serial/containers/README.md). Compare both builds and 7-Zip Ultra on the same inputs. The sample changed from the previous 951 files. The single-worker gap went from 11.51% to 11.06%, saving 2,401,819 bytes. Eight workers saved 2,467,166 bytes.
- [x] Measure repeat distances in large ZIP files and short matches in MPEG-4 Part 2 video. Wider history saved 38.2% on the ZIP folder alone. The full backup already used this layout. The video search saved 1.48 MB standalone at a 28.6% creation cost.
- [x] Check 318 full restores including warmups and the alternative video trial, 132 selected restores with both readers, three corrupted archives with no partial output, Windows and Linux engine and mutation suites, and earlier-reader compatibility.
- Earlier extraction target. Mixed creation took 1.6% less time on one worker and 2.1% more on eight. Immediate restore took 6.3% and 7.3% longer. Existing archive pairs took 2.0% longer and 1.6% less time respectively. Ten repeated Silesia pairs differed by 0.6%. Recheck on an independent idle host.
- Earlier targets were ZIP restore peak memory from 41 MiB toward 14 MiB and eight-worker mixed creation from 193 toward 178 MiB. Investigate reusing decoded history without copying.
- The earlier reference gap to Ultra was 59,990,819 bytes. Investigate the large standalone gaps in Video, Office and Notes, then measure the full backup again before counting any gain.

### Earlier Balanced work on 951 files

- [x] [Recheck Balanced on 951 files and Silesia](benchmarks/v6-serial/reuse/README.md) against `5ffee1f` (earlier speed), `0669b2e` (previous compression) and 7-Zip 26.06 Ultra. Single-worker creation fell from 3,692 to 2,750 ms. Eight workers recovered 85% of the prior time penalty. Peak creation memory fell 21.2% and 7.2% respectively.
- [x] Reuse binary match indexes and select likely text settings before running a second full compression pass. The mixed archive shrank by 2,197,680 bytes on one worker and 2,667,178 on eight. Five individual folders improved and nine tied. Silesia shrank by 31,850 bytes.
- [x] Check v6 interoperability, edited archives, full and selected restores, the Windows and Linux engine suites and all six mutation tests on both platforms. Verify all timed restores byte for byte.
- Idle-host follow-up carried forward. Under load, the first three-way run showed a 9.1% single-thread slowdown. Ten alternating pairs favored the candidate by 2.2%. A separate six-pair check showed 1.1% less CPU time and 0.8% less elapsed time. The immediate eight-worker restore took 6.6% longer in the first run and 4.1% less time in a ten-pair repeat. Monitor the longer eight-worker dependency chain (12 to 13 links) and the extra 1.15 MiB of restore memory on Silesia.
- The gap to Ultra was 57,372,865 bytes (10.18% on this sample). Video did not shrink, and Archives saved only 19,283 bytes standalone.

### Previous Balanced search

- [x] [Close 21.9% of the remaining gap on the 939-file backup](benchmarks/v6-serial/ratio/README.md). Against 5ffee1f, improved binary matching saved 8.43 MB and text and decimal searches saved 7.67 MB. The gap to Ultra fell from 12.89% to 10.07%. Silesia shrank 2.1%. No individual group grew.
- [x] Keep v6 compatible with previous readers. Check every matching frame length and CRC, all restored bytes and actual history dependencies. Repeat the Windows and Linux library tests, mutation tests and compatibility checks.
- [x] Bound large Balanced jobs at six or more workers. Eight-worker peak memory fell 4.7% for creation and 2.4% for restore. Single-worker restore memory rose 0.22 MiB on the backup. Fixed-archive restore speed held up, but single-worker extraction immediately after creation took 6.5% longer.
- [x] Compare the extra compression pass with direct text selection and a reusable match index. See the 951-file results above for the remaining eight-worker cost.
- [x] Measure the 57,446,849-byte gap on the earlier 939-file backup. Rebuild all baselines whenever the sample changes.

### Earlier Balanced measurements

- [x] [Compare v6 with 0.12.0 and 7-Zip Ultra on a fresh mixed backup and Silesia](benchmarks/v6-serial/balanced/README.md). Use the same 941 files for all three tools. Balanced saved 1,259,238 bytes on the backup, matched the previous archive size on Silesia and avoided size regressions across all 14 file groups.
- [x] Limit concurrent searches for sparse binary matches. With eight workers, Balanced saved 264,144 bytes and cut peak restore memory 16.7%. Creation took 2.4% longer. The full parallel search needed 42 MiB more peak memory during creation and was dropped.
- [x] Reduce retained history. Against 0.12.0, median single-worker peak restore memory fell 7.3% for Balanced and 29.5% for Small on the backup. Silesia fell 26.2% and 29.0% respectively. The writer updates reference flags on unencrypted stages only. Existing encrypted streams still work.
- [x] Check the window boundary, expired sources and an intermediate flush. Confirm complete and selective restores, password-protected archives, old-reader compatibility, Windows and Linux library tests and six mutation targets on both platforms.
- [x] Identify the biggest size gaps. On this sample Balanced took 659 ms to restore against Ultra’s 6,837 ms, but needs to save another 69,765,693 bytes. Prioritize repeated content across large files. Video and archived files have the largest absolute gaps when packed separately. Check Notes and Source for cross-block matches as well.
- Reducing Small decode time moved to [open work](#open-work). Small beat Ultra on Silesia size only. It took 3.3× as long to restore the mixed backup and used 7.6% more storage. The memory improvement did not deliver a consistent speedup.

## 0.12.0 · QFold v6 performance

### Single-thread competition on v6 Small

- [x] [Rerun Ultra, Balanced and Small on 920 real files and Silesia](benchmarks/v6-serial/small/README.md). The new sample differs from the earlier 940-file run, so both QFold baselines and 7-Zip archives were recreated. The development Small writer saved 28,887,908 bytes on this backup. Silesia kept its exact size.
- [x] Give Small the same opportunity to reuse earlier binary data as Balanced. Include all copy and residual costs. Compare the address transform on short executables and Zstandard on near-raw LZMA frames. No frame grew on either workload. Both presets still write v6.
- [x] Check eight PPMd optimizations. The strongest variant won three of six pairs across the 44 Silesia PPMd frames. Retain the current decoder.
- [x] Verify full and selective extraction with the installed 0.11.1 reader. Reject corrupted patch dependencies before publication. Windows release tests passed (195 passed, six ignored), including the six mutation targets rerun with 100,000 cases per randomized target.
- Beating 7-Zip Ultra in the same preset moved to [open work](#open-work). Small still needed to save 23,638,221 bytes and cut restore time from 20.27 to below 6.56 seconds on this mixed sample. Balanced restored in 0.59 seconds with a 12.0% larger archive than Ultra.
- PPMd-heavy video, CSV and source data moved to [open work](#open-work).
- [x] Compare all 14 sample folders separately. Balanced led all 14 extraction medians. Small won size on CSV and Notes, Ultra on the other 12. No preset consistently won both measures. All 374 logged restores and four cross-version restores passed.
- The cost of retaining potential patch sources moved to [open work](#open-work). Peak Small restore memory rose from 28.95 to 46.79 MiB on the mixed backup. The NumPy recheck took 1.5% longer with revised Small, losing nine of ten pairs.

### Previous single-thread results

- [x] [Compare v6 and 7-Zip Ultra on the same saved archives](benchmarks/v6-serial/README.md). The revised writer kept identical bytes on Silesia, the generated sensor CSV and a private 940-file sample. On the mixed sample, Balanced restored in 0.645 s, 7-Zip in 7.059 s and Small in 22.366 s using one logical CPU. 7-Zip made the smallest mixed archive. These are Linux results on RAM storage in WSL 2.
- [x] Speed up numeric reconstruction. The sensor CSV took 20.1% less time to restore with Small and 21.4% less with Balanced. Each beat its earlier reader in all 15 pairs. This workload specifically exercises numeric columns.
- [x] Reset compatible LZMA dictionaries between serial frames, use validated directory records for final timestamps, and try PPMd first on likely text in Small. Full-backup Small restore time was effectively unchanged. See the [comparison and regressions](benchmarks/v6-serial/README.md) for other costs.
- [x] Measure Small creation on the complete Dickens and XML files from Silesia. Creation time fell 13.6% and 12.8% respectively, with identical archive bytes. Peak creation memory increased 5.3 and 2.6 MiB. Restore time stayed within 2%.
- [x] Compare eight-thread Balanced with TAR.Zst and TAR.LZ4 on the mixed folder. Balanced restored fastest and saved the most MiB per second. TAR.Zst created fastest. TAR.LZ4 used the least memory.
- [x] Check Windows release-mode engine tests (190 passed, six ignored), Linux release-mode library tests (97 passed, four ignored), formatting, Clippy, the v7 lab build check, old-reader compatibility and the six mutation checks on both platforms with 100,000 cases per randomized target.
### Earlier competition results

- [x] [Profile the v6 writer and compare complete archives](benchmarks/v6-competition/README.md). Build block indexes concurrently and share retained input buffers. Across six alternating pairs in Linux on WSL 2, creating a mixed 989 MiB backup took 7.0% less time and 18.0% less peak memory. All 14 archives including warmups were byte-identical and every restore passed. Extraction was effectively tied. Windows median creation times for Balanced were within 2% of baseline on four short inputs in a ten-pair recheck.
- [x] Extend Small's matches into identical bytes at both ends of a single shared region. The synthetic shifted revisions fell from 1,997,325 to 1,081,935 bytes. Creation took 12.47 ms instead of 9.89 ms. The installed 0.11.1 reader restored the revised archive.
- [x] [Check high-compression sizes](benchmarks/v6-competition/README.md#size-at-high-compression). QFold Small produced the smallest archive on four public corpora and three synthetic inputs against 7-Zip Ultra with LZMA2 or PPMd, RAR Best and TAR.XZ Small. Every method expanded random data. All 35 archives passed testing and byte-for-byte restoration.
- [x] Validate formatting, engine Clippy with warnings denied, 185 passing release-mode engine tests (six ignored) and the compatibility script with 0.4.0 and 0.11.1 readers. No format change.
- Small creation time moved to [open work](#open-work). [Creating 15 newer test sets now takes 28 to 31% less time](benchmarks/shared-blocks/README.md#size-and-creation). The public corpora and sensor data are not repeated yet.
- Extending the mixed comparison to RAR, native Windows storage and a second CPU moved to [open work](#open-work).

## 0.11.1 · released

- [x] Clear a file list selection with **Esc** or **Clear selection**, then start a fresh selection with **Add**. Verified both actions and minimum-size layouts in five languages and both themes. Passed 67 desktop tests, formatting, Clippy and the previous release updater check.
- [x] Read QFold v1–v6, verify all 13 writable formats byte for byte, and upgrade the Android preview from 0.11.0 on the Android 15 x86-64 emulator.
- [x] Fix [Add folder selection](docs/desktop/README.md#choose-folders-after-pressing-add). Reproduced 0.11.0 entering the selected folder after the Windows chooser returned. Verified the revised desktop with a single folder icon and **Open**, then with two folders from the native chooser. Passed 66 desktop tests (four ignored), including minimum-size light and dark layouts, formatting and Clippy.
- [x] Bundle the [Windows 11 menu](packaging/windows/README.md) in Setup. Require the matching package for installs and updates before copying the app. Keep classic commands independent. Built the installer and tested package recognition, version mismatch and valid and invalid hashes without changing the installed app.
- [x] Exercise Windows 11 Setup with a separate package identity and isolated registration paths. Fixed the administrator prompt, checked a fresh test install, upgraded the test copy from 0.11.0 with the old menu DLL open, verified the relaunch and matching package, blocked removal with the desktop running and verified clean removal after closing it.
- [x] Published 0.11.1 after the platform checks. Verified the installed Windows build and menu. The test installer simulated a rejected elevation request. Both live attempts registered the upgrade, so an actual declined Windows prompt remains unverified.
- A real declined prompt and the signed MSIX migration moved to [open work](#open-work).

## 0.11.0 · released

- [x] [Compare stable v6 on a 9.99 GiB mixed folder](benchmarks/v6-real/README.md). Borrow v7’s bounded workspace reuse, release redundant indexes and rebuild patches in their output buffers. Skip repeated parent creation and batch Windows directory timestamps. On this PC median creation time fell from 7.89 to 7.71 seconds, peak creation memory fell from 192.45 to 182.57 MiB and full extraction time fell from 10.93 to 9.88 seconds. All ten mixed archives were byte-identical. Results vary by workload.
- [x] [Repeat the mixed backup and investigate document and source restores](benchmarks/v6-real/reader/README.md). Batch Windows writes from verified frames and use the streaming path for directory-heavy trees. Against 5525e09, full extraction went from 9.32 to 9.21 seconds. Fixed-archive medians fell 1.72% for documents and 3.02% for source. Source code is effectively tied with the earlier 212c2e4 build. The mixed archives matched byte for byte. Silesia and the four snapshots took slightly longer to restore.
- [x] Check the retained reader with 176 engine tests, six mutation tests at 100,000 cases per target, earlier readers 0.5.0, 0.9.0 and 0.10.0, and 330 byte-verified restores across all reported trials including warmups and the discarded variant.
- [x] [Compare all six orders on document and Silesia restores](benchmarks/v6-real/restore/README.md). Short runs now write directly from verified bytes without a worker handoff. The decoder can reserve bounded space for future Zstandard payloads. Document extraction immediately after creation improved from 764 to 678 ms across 18 rounds against 0a06000. Silesia was effectively tied at 69.61 vs 69.36 ms over 24 rounds. Both returned to roughly the earlier 5525e09 performance. Keep the [prior variability and discarded duplicate-file experiment](benchmarks/v6-real/reader/RESULTS.md#duplicate-file-trial) visible.
- [x] [Repeat the real-life backup on both readers](benchmarks/v6-real/restore/RESULTS.md). Restoring a saved 9.99 GiB backup was effectively tied at 11.76 vs 11.72 s over six pairs. All builds produced byte-identical archives within each workload. All 230 restores including warmups matched their sources. Passed 179 engine tests (four ignored), parser mutation checks with 100,000 cases per randomized target, formatting, Clippy and compatibility with 0.5.0, 0.9.0 and 0.10.0.
- [x] [Retest the full backup and source code](benchmarks/v6-real/pipeline/README.md). Reserve one worker for concurrent folder creation on large Windows trees, partition short file runs evenly and reuse initialized Zstandard input storage. Against 8f47021, mixed extraction immediately after creation fell from 8.546 to 8.370 s (3/3 wins), extraction from a saved archive from 11.209 to 11.023 s (4/4) and source code from 1.810 to 1.752 s (4/6). Peak mixed extraction memory rose 1.32 MiB. The mixed archives were byte-identical within this study. All 254 restores including the [development trials](benchmarks/v6-real/pipeline/TRIALS.md) matched their sources.
- [x] Validate staged folder creation and recycled decoder inputs. Passed 181 Windows engine tests (four ignored), six release parser tests with 100,000 cases per randomized target, formatting, Clippy and compatibility checks using 0.5.0, 0.9.0 and 0.10.0.
- [x] [Repeat the table comparison and reduce extraction memory](benchmarks/v6-real/memory/README.md). Read recipe sources and directory timestamps from the verified index. Retain normal decoder depth after [four- and five-frame trials](benchmarks/v6-real/memory/TRIALS.md) gave inconsistent speed. Against c512abf, full extraction after creation fell from 10.024 to 9.173 s and saved-backup extraction from 9.139 to 8.396 s (two pairs each). Peak extraction memory fell by about 1.8 MiB on both. All 546 restores across the development trials and final comparison passed byte checks. Archive hashes matched within each creation test.
- [x] Checked the final reader with 183 passing engine tests (four ignored), six release parser tests, Clippy, formatting and compatibility checks using 0.5.0, 0.9.0 and 0.10.0.
- [x] [Separate in-memory verification from full restoration on a 1 GiB panel](benchmarks/v6-real/low-write/README.md). Share short writes across the reader and up to three workers. Process Windows directory timestamps concurrently starting at 32 folders. On RAM-backed WSL storage, CSV restore time fell 6.22%, PDF 3.27% and Office 2.83%. Mixed time rose 1.23% (two wins in four pairs). Parquet and video slowdowns did not repeat. All 244 restores matched the source and archive hashes matched between builds. The mixed archive verified from memory in 152.81 ms. Passed 99 release library tests and 10 indexed integration tests, formatting, Clippy and compatibility checks with 0.5.0, 0.9.0 and 0.10.0.
- Routine comparisons with the [1 GiB runner](benchmarks/v6-real/low_write.py) moved to [open work](#open-work).
- [x] Recheck table restores against the published predecessor. Small native CSV and Parquet samples took 1.2% and 4.5% less time, and mixed tables were effectively tied. The [1.5 GiB synthetic Windows run](https://github.com/La2o/QuarkFold/actions/runs/50016861394) measured 936 ms versus 1,131 ms for 0.10.0 and 961 ms for c512abf. All 21 restores matched.
- The variability on the original private table collection moved to [open work](#open-work). [Final timings](benchmarks/v6-real/memory/retained/RESULTS.md) show +5.50% after creation (eight pairs) and +6.08% from a saved archive (six pairs).
- Repeating the mixed-folder run on a second drive and another CPU moved to [open work](#open-work).
- [x] [Profile KittenRed’s block threshold on the same backup](benchmarks/v6-real/README.md#what-kittenred-suggests-for-v6). No compressed v6 frame saved fewer than 128 bytes. Keep the current rule.
- [x] [Batch patch validation and test equal-size match choices](benchmarks/v6-real/reader/README.md#choosing-equal-size-matches). Selective dependency probing now needs nine reads for the largest copy table. Decode common record widths with portable fixed-size loops. The offline choice of shorter dependencies saved 0.41 ms on synthetic revisions. Keep the writer unchanged pending evidence that the search cost is worthwhile.

- [x] Make **Add** accept files and folders together. Test multi-selection, double-click navigation, cancellation and the existing direct selection shortcut.
- [x] Add [compression sliders](docs/desktop/README.md#choose-a-compression-level) for nine formats. Keep manual levels out of comparisons. Check the XZ level 9 dictionary and restore bytes for every adjustable format. Check unsupported levels before creating output.
- [x] Simplify creation hints and translate the new controls in Spanish, Arabic, German and French. Check the picker and level controls at 830 × 480 in light and dark themes.
- [x] Profile the [Silesia Small archive](benchmarks/reliability-010/README.md) locally. Of 211,938,580 bytes, 86,927,107 used PPMd in 44 frames. Median one-thread frame decoding took 3.479 s for PPMd and 0.648 s for 62 LZMA-family frames, including inverse transforms and excluding disk I/O and checksum time. One warmup, three passes, every frame CRC checked. This is a diagnostic on one archive.
- Faster PPMd decoding moved to [open work](#open-work). Replacing those 44 frames with the writer’s standard LZMA candidate added 3,751,301 payload bytes, erasing the size advantage over 7-Zip LZMA2. Keep the Small settings unchanged.
- [x] Passed the [three-platform release check](https://github.com/La2o/QuarkFold/actions/runs/50015827030) and [desktop CI](https://github.com/La2o/QuarkFold/actions/runs/50016939244) on 7669439. Published 0.11.0 and verified all 12 asset digests, the public updater signature and the installed Windows binaries.

## 0.10.0 reliability and comparisons · released

- [x] Carry Internet and Restricted Windows download marks to staged output before writing file data. Test ZIP, 7Z, compressed TAR and QFold, including selected and encrypted cases, empty files and rollback. Keep URLs out of restored files.
- [x] Report the offending path by default. Add **Skip and report** to creation and ZIP/TAR extraction, with an explicit TAR option for relative symlinks to included regular files. Test a Windows junction and Unix symlinks. Restore safe ZIP/TAR Unix permissions and apply directory timestamps last. [Limits](GUIDE.md#links-and-permissions) include ownership, ACLs and other special entries.
- [x] Document [v6 stability](QFOLD.md#format-history-and-compatibility). Read the fixed v1–v6 samples. Check new Balanced, Fast, Small, thorough, checkpointed and edited archives with 0.5.0 and 0.9.0 Windows readers. Keep the v7 writer out of the app.
- [x] Add [seeded parser mutation tests](fuzz/README.md) to normal tests and a scheduled workflow. Seed 20261216 passed 100,000 cases per target on Windows and Ubuntu under WSL. Coverage is limited to member names, the indexed directory and Zarr chunks.
- [x] Lead the comparison with creation and verification throughput, retain elapsed times on hover and in exports, and show savings per second separately. Refresh both [README](README.md#compare-once-save-your-choice) screenshots on Canterbury. Move the full reference to the [user guide](GUIDE.md) and track [agent instructions](AGENTS.md).
- [x] Compare v6 Small with [7-Zip PPMd and LZMA2](benchmarks/reliability-010/README.md) using a single Silesia archive per method, one thread and verified full extractions.
- [x] Run Windows workspace tests in release mode (224 passed, 8 ignored), v6 and v7 examples (44 passed), formatting and Clippy including the Android and Zarr crates. Separately run both optional 7-Zip interoperability tests for passwords and solid archives against 26.06. Both passed.
- [x] Check all 13 writable formats between Windows 11 and Ubuntu 24.04 under WSL. Each system created one archive per format and restored both sets. All 52 restores matched the sample tree, including source code, a PNG, an empty file and directory, and an Arabic-named inert `.cmd`. All 26 Windows extractions from marked archives carried the Internet zone to every output file.
- [x] Build Android 0.10.0-preview1 for ARM64 and x86-64 with the local development key. Run storage, cancellation and retry tests and [exchange v6 archives with Windows](android/README.md#0100-development-check) on Android 15 x86-64. Physical ARM64 remains open.
- [x] Run the [hosted mutation campaign](https://github.com/La2o/QuarkFold/actions/runs/49730597269) on Ubuntu with seed 20261216. All three targets passed.
- [x] Check [Ubuntu and Intel Mac archive regressions](https://github.com/La2o/QuarkFold/actions/runs/49730583504). All 300 measured restores matched. Each host also read six v5 archives with the current reader. [Tables and raw data](benchmarks/reliability-010/README.md#hosted-compatibility-and-performance) include slower restores.
- [x] [Hosted Windows, Apple silicon, Linux and Zarr checks](https://github.com/La2o/QuarkFold/actions/runs/49730583537) passed, including CLI compatibility, Windows installer creation, clean install, Explorer actions and uninstall.
- [x] Profile v6 Balanced snapshot extraction on a local Ryzen 7 9800X3D. Reconstruct independent patches concurrently and release expired history. [Windows measurements](benchmarks/restore-010/README.md) compare the same v6 archives. At three threads median extraction fell from 21.47 to 17.85 ms and peak memory from 32.07 to 26.11 MiB. Single-thread timing barely changed. Silesia extraction was 2.6% slower initially and 1.2% slower in a repeat with 24 pairs. All 194 restores matched. This Silesia archive has no patch frames.
- [x] Add Create ms and Test ms directly beside their MiB/s columns. Check both themes at the minimum viewport at 100% and 150% scaling and refresh both [Canterbury screenshots](README.md#compare-once-save-your-choice).
- [x] Extend [mutation testing](fuzz/README.md) to v6 patch dependencies. Windows passed 100,000 cases per target with seed 20261216, plus interleaved chain, corruption and old-reader checks.
- [x] Repeat the fixed-archive tests on [Ubuntu in WSL 2](benchmarks/restore-010/README.md#ubuntu-2404-in-wsl-2). Snapshot extraction went from 22.88 to 15.67 ms with three threads. All 194 restores matched. The 24-pair Silesia repeat was 0.5% slower.
- [x] Repeat [hosted v5 and v6 comparisons](benchmarks/restore-010/README.md#hosted-v5-comparison) on Ubuntu and Intel macOS. All 300 measured restores and 12 v5 cross-reads matched. Snapshots and Silesia restored faster with v6 on both hosts this time. The Intel v5 Silesia baseline varied substantially between runs.
- [x] Run 226 active Windows tests and [400,000 hosted parser mutations](https://github.com/La2o/QuarkFold/actions/runs/49796022833). The updater also verified the published 0.6.0 checksum and signature without installation.
- [x] [Profile non-patch frames and repeat Silesia](benchmarks/decode-010/README.md). Reuse delta storage, reconstruct samples in groups of eight and unshuffle in tiles. Windows median extraction fell from 69.75 to 68.14 ms and WSL from 56.27 to 52.40 ms. Both also beat the pre-regression build in separate 24-pair repeats. On a hosted Intel Xeon, the revised reader won all 24 pairs against the previous build (101.37 → 97.76 ms). Archive bytes matched within each comparison.
- [x] Add inverse delta and shuffle mutations after the Zstandard stage. Run 100,000 cases per target on Windows with seed 20261216, 500,000 across the five targets. Recheck v1–v6 samples and v6 interoperability with 0.5.0 and 0.9.0.
- [x] [Windows, Apple silicon, Linux and Zarr checks](https://github.com/La2o/QuarkFold/actions/runs/49795989393) passed on the revised reader. On the Windows runner, Setup upgraded the pinned 0.6.0 release, waited for the requesting process, reopened the app and passed the Explorer and uninstall checks.
- [x] Repeat the Windows release-mode suite (229 passed, 8 ignored), formatting, Clippy and the [Windows, Linux, Apple silicon and Zarr checks](https://github.com/La2o/QuarkFold/actions/runs/49803466855). On Windows NTFS and WSL ext4, archive all 580 tracked files at `4612684` using Fast, Balanced and Small. All 18 restores matched, including the six with the Windows 0.5.0 reader.
- [x] [Separate the Intel Mac reader and format comparisons](benchmarks/readers-010/README.md#intel-mac). All 68 restores matched. Revised v6 beat legacy v5 in 11 of 16 pairs. Against the previous v6 reader the paired median and separate medians disagreed.
- [x] [Repeat the Intel comparison](benchmarks/paired-015/RESULTS.md#older-archives-on-intel-mac) on a hosted Intel Mac and locally on Linux with three archive generations. Both runs verified all 78 trials. The two readers split the new v6 rounds evenly. A quiet-machine speed claim remains open.
- [x] Enable Dependabot alerts and security updates, [informational engine coverage](https://app.codecov.io/gh/La2o/QuarkFold) and [guided fuzzing](fuzz/README.md) for row parsing and reversible filters.
- [x] Review [the first CodeQL results](https://github.com/La2o/QuarkFold/actions/runs/49812382678). The 29 Rust warnings covered 26 test fixtures, one disposable example password and two UI field identifiers. No exclusions were added. The [guided fuzz smoke run](https://github.com/La2o/QuarkFold/actions/runs/49812796998) completed 245,386 row parser executions and 282,620 filter executions. Add a Unix regression test covering direct link selection, rejection without output and an exact restore after skipping the link.
- [x] [Rehearse desktop packaging](https://github.com/La2o/QuarkFold/actions/runs/49812790964) on commit `083458c`. Windows Setup and Explorer tests, AppImage, Apple silicon builds and all three portable packages passed. Rechecked the seven SHA-256 entries locally and compared the portable archives’ embedded notices with the shared copy. This was an unsigned rehearsal.
- [x] Complete the [desktop and Zarr checks](https://github.com/La2o/QuarkFold/actions/runs/49812260994) for the reader update. The Apple silicon job passed after retrying the initial runner allocation failure.
- [x] Refresh the desktop toolbar, add parent folder navigation, path copying, filter reset and sortable columns. Add [five desktop languages](crates/app/locales/README.md) with saved preferences and a contribution guide. Check the browser and creation actions at 830 × 480 in light and dark themes.
- Translations, their review and full bidirectional layout support moved to [open work](#open-work).
- [x] Publish 0.10.0 at `aa25068` after [desktop and Zarr checks](https://github.com/La2o/QuarkFold/actions/runs/49822159907), [release packaging](https://github.com/La2o/QuarkFold/actions/runs/49822573334) and [CodeQL](https://github.com/La2o/QuarkFold/actions/runs/49822159819). Verify all 12 public asset digests, signed Windows updater download, Windows upgrade from 0.9.0 and Android preview upgrade on an Android 15 x86-64 emulator. Physical ARM64 remains untested.
- [x] Move all six packages and checksums on the [download site](https://quarkfold.la2o.chatgpt.site) to GitHub latest-release links. Verify the redirects after publication.
- More reader mutation coverage and backups on additional filesystems moved to [open work](#open-work).

### V7 readiness

**Recommendation.** Keep v6 as the folder writer. Prioritize real folder restores and compatible memory improvements to v6. Resume v7 promotion work when the indexed writer can match v6 on a reproducible multi-folder workload for archive size and restore time. A single-file result alone cannot establish that.

- [x] [Reduce v7 planning and extraction costs](benchmarks/v7-cost/README.md). On Windows full Silesia, estimated creation time fell from 377 to 332 seconds and peak memory fell from 415 to 303 MiB. The common first pass alone took 293 seconds. Serial extraction reached 190.62 MiB/s at 26.74 MiB peak, previously 188.14 at 38.51 MiB. One of three passes was slower. The 23 single-frame inputs lost 1.15% throughput and the extra TARs were essentially flat. All 2,709 restores passed. All 172 revised plans matched the pinned archive hashes on 43 inputs.
- [x] [Preserve multiple top-level folders](QFOLD-V7.md#indexed-bundles) in a single portable bundle. Bound creation to four concurrent frames, check deterministic output against a serial writer and test selective extraction, duplicate roots and rollback. The portable directory codec remains separate from single-file Compact.

- [x] [Test a size-capped planner and new integrity path](benchmarks/v7-architecture/README.md). Three single-thread Windows Silesia runs improved throughput by 12.92%, 13.13% and 13.30% over the previous Compact reader. The 43 planned archives never grew. All 4,824 serial restores matched across both trials. The prior reader cleanly rejected every new archive. Old archives do not get the gain automatically.
- [x] [Add an indexed portable bundle](QFOLD-V7.md#indexed-bundles) with optional age protection, listing, file and subtree extraction, bounds checks and rollback. Test rANS and Zstandard alternatives. No rANS payload fit the 88 existing frame budgets.
- Bounded cross-file reuse for indexed bundles moved to [open work](#open-work).
- The gates for promoting v7 moved to [open work](#open-work).

- [x] [Compare serial Compact against 7-Zip](benchmarks/v7-compact-serial/README.md) on the same inputs with fixed archives per format. Reuse the inverse-sort workspace, improve LZP expansion and test a separate Windows entropy build. Pooled Silesia throughput rose from 163.68 to 169.52 MiB/s, or 170.91 with the optional patch, against 170.02 for 7-Zip. Compact retained 45,395,111 bytes. All 2,844 final restores matched byte for byte. Both native builds passed 56 tests each.
- [x] [Retest Webster and OSDB](benchmarks/v7-compact-repeat/README.md) with shared input storage, faster line restoration and optional Windows decoder changes. Across 24 serial trials per file the tuned median fell 4.8% on Webster and rose 0.6% on OSDB. All 2,844 restores matched. Both native builds passed 57 tests each. The archive hashes stayed fixed.
- [x] [Replace fast QLFC in two v7 lab builds](benchmarks/v7-qlfc/README.md). The native entropy stage improved 0.5% on 17 frames. Full Silesia reached 149.45 MiB/s versus 148.65 for 7-Zip and 141.19 for bounded Rust. All 2,844 restores matched on fixed archives. Native passed 57 tests and Rust passed 61. Neither replacement is enabled by default.
- [x] [Test interleaving two entropy streams on one thread](benchmarks/v7-interleave/README.md). The paired decoder took 14.8% longer in isolation and 5.8% longer to restore the four affected files. Peak memory grew from 27.11 to 27.52 MiB and parallel extraction changed from 483.46 to 483.96 ms. All 2,844 restores matched. Keep interleaving off.
- [x] [Profile single-stream rank and run decoding](benchmarks/v7-rank-run/README.md). Rank accounted for 69.9% of binary decisions across 17 frames. Targeting AVX2 changed extraction on the four affected files from 668.85 to 668.87 ms. Updating predictions earlier took 683.41 ms. Keep both optional. All 2,844 restores matched and each timed build passed 57 tests.
- [x] [Test longer symbol moves for OSDB](benchmarks/v7-osdb/README.md). With fixed CPU affinity, Local cut OSDB extraction from 105.23 to 101.45 ms and beat Previous in 20/24 rounds. The three text files took 0.6% longer. Peak working set grew 0.86 MiB. All 4,140 restores matched on fixed archives and all three builds passed 57 tests each. Keep these changes optional.
- A repeatable serial lead across CPUs moved to [open work](#open-work). [Local won 14/24 Silesia rounds](benchmarks/v7-osdb/PINNED.md) against 7-Zip and 0/24 on OSDB.
- [x] Stream plain PPMd into private staging in 128 KiB chunks and reuse the model allocation between independent frames in v7 Small. [Paired Windows benchmarks](benchmarks/v7-ppmd/README.md) on seven full Silesia files measured 4.2% less serial extraction time and 1.9% less on repeat. Peak memory fell about 12% both times. All 4,086 restores matched byte for byte on fixed archives and all 54 native tests passed. Keep profile-guided builds optional. Compact still needs separate work.
- [x] Reject impossible archive lengths before decoding. Test hand-built records for revisions 1–8, including 104 corrupt cases with recomputed outer checksums and no published output. All 49 native lab tests passed on Windows.
- Replacing or validating the native entropy decoder moved to [open work](#open-work). Retain local-only verification until then.
- [x] [Repeat Compact on another CPU](benchmarks/decode-010/README.md#how-close-is-compact-to-fast). Interleave four inverse BWT walks on large partitions. Parallel extraction time fell 2.9% on Windows and 13.4% on hosted Ubuntu. The 12 Compact hashes matched on both hosts. Peak memory was flat on Windows and fell from 101.05 to 91.13 MiB on the Xeon. All 5,004 restores in the paired and wider comparisons passed.
- Peak memory on Webster under Linux and the remaining gap to Fast moved to [open work](#open-work).

## 0.9.0 release and follow-up

- [x] [Windows, Linux, Apple silicon and Zarr checks](https://github.com/La2o/QuarkFold/actions/runs/49705308066) and [Linux and Intel Mac regressions](https://github.com/La2o/QuarkFold/actions/runs/49705308463) passed. Verified the updater signature, all 12 published asset digests, v1 through v6 reads, 13 writer round trips, AppImage launch and a Windows upgrade from 0.8.0.
- [x] [Compare all twelve complete Silesia files separately](benchmarks/v7-small/SILESIA.md). All 420 restores matched. V7 Small reduced total payload by 0.16% while summed median restore time rose by 0.7%. It needs faster decoding on large text inputs before adoption.
- [x] [Measure creation memory on Parquet](benchmarks/v7-small/SILESIA.md#separate-memory-check-on-parquet). A 64 MiB worker target reduced peak working set from 106.52 to 56.45 MiB on repeat. Retest on additional inputs before changing automatic worker selection.
- [x] Use the current stable QFold format automatically for create, compare and edited copies. Check retired CLI switches, older archives, indexed selections and the desktop queue.
- [x] [Compare v7 standalone Small](benchmarks/v7-small/README.md) on all 23 inputs, including the extra-space v6 control. All 1,495 restores passed. Seven payloads shrank. Twelve still used PPMd.
- [x] [Overlap output writes and hashing](benchmarks/v7-ordered-next/RESULTS.md). Recovery improved on nine of ten patches and all three synthetic moves. All 588 restores passed.
- [x] Test a signed preview upgrade on the Android 15 x86-64 emulator. Updating 0.8.0-preview1 to 0.9.0-preview1 preserved the signing identity and launched successfully.
- [x] [Compare v7 Compact with v7 Small, v7 pack, v6 Fast and 7-Zip](benchmarks/v7-bsc/README.md). The lab replaced 11 of 12 PPMd frames in the one-frame suite and 20 of 22 in the full suite. No payload grew. All 35 direct encodes matched the refined archives and all 1,362 restores passed. Serial extraction improved from 1,504 to 555 ms and 4,102 to 1,422 ms respectively. V6 Fast still won every serial timing.
- [x] Test parallel decoding of independent Small and Compact frames. Compact took 640 ms on complete Silesia with four workers, at 90.61 MiB highest median peak versus 27.04 MiB serial.
- [x] [Profile and optimize Webster and Mozilla](benchmarks/v7-restore/README.md). Webster fell from 492 to 404 ms serially. Mozilla fell from 114 to 88 ms in parallel with 5.94 MiB more peak memory. Its serial timing was nearly unchanged. All 2,046 benchmark restores and 70 cross-revision restores matched. None of the 80 frame payloads grew.
- [x] Show Create MiB/s and Test MiB/s next to elapsed times, export both rates and keep Saved MiB/s separate. Check the minimum window at 100% and 150% scaling.
- [x] [Reduce Compact extraction memory and retest the three remaining PPMd frames](benchmarks/v7-memory/README.md). Full Silesia parallel peak fell from 90.56 to 67.78 MiB and time fell from 727 to 662 ms. All 2,130 benchmark restores matched, including Calgary and Canterbury. No frame grew. The new reader restored 35 previous archives and the old reader cleanly rejected all 35 new ones.
- [x] [Compare mixed-content frames and lower parallel memory on Mozilla](benchmarks/v7-mixed/README.md). Calgary fell from 238.39 to 60.64 ms and shrank 7,426 bytes. Mozilla parallel peak fell from 51.05 to 47.58 MiB at almost unchanged time. Full Silesia parallel peak fell 7.0%. All 2,886 benchmark restores matched and no frame grew. Added eight-thread Fast and 7-Zip controls, six package TARs and a separate Calgary creation check.
- [x] [Optimize Webster, Dickens and rust-embed](benchmarks/v7-entropy/README.md). Full Silesia parallel extraction fell from 711 to 651 ms and peak memory from 64.02 to 59.20 MiB. Rust-embed shrank by 52,707 bytes and restored in 26.28 ms serially, down from 145.06 ms. All 3,506 benchmark restores and 86 cross-revision restores matched. No frame grew.
- [x] [Run three rounds of reader improvements](benchmarks/v7-parallel/README.md) without changing Compact revision 8. Full Silesia parallel time went from 518 to 504 ms and peak memory from 59.06 to 47.67 MiB. The previous and current builds produced identical archives for all 43 inputs. All 3,506 benchmark restores and 172 compatibility checks matched. The JPEG transform also restored 28 additional accepted samples exactly.
- [x] [Check LZP expansion in Rust, reuse the prediction buffer and retest Compact](benchmarks/readers-010/README.md). All 43 Compact hashes were preserved. All 4,534 Compact and control restores matched across Windows, hosted Ubuntu and WSL, including warmups. In the longer Windows rotation parallel Silesia extraction changed from 486.89 to 484.62 ms at 47.71 MiB. The Linux peak increased on Webster. Fixing the mapping threshold on WSL reduced peak RSS but added 12% to extraction time.
- The gap to Fast moved to [open work](#open-work). It was 484.62 vs 156.35 ms parallel and 1,249.85 vs 254.32 ms serial on Windows.
- The requirements for native decoding moved to [open work](#open-work). Keep it restricted to trusted local trials.
- [x] Add [indexed bundles](QFOLD-V7.md#indexed-bundles) to the v7 lab with directory listing, exact member and subtree selection, optional password protection and Windows download warnings. These use independent portable frames. Compact remains a separate single-file experiment.

## 0.8.0 release

- [x] Add a signed space savings rate to the desktop comparison, spreadsheet export and CLI. Give the highest positive rate a green check. Keep archive size and elapsed times visible.
- [x] Compare all 13 built-in writers with 7-Zip and RAR on four public corpora. [Report and raw measurements](benchmarks/efficiency/README.md) separate synthetic snapshots and noise.
- [x] Package the Linux CLI and desktop app as a single [x86-64 AppImage](packaging/linux/README.md). Check the glibc requirement and exercise both mounted and extracted launch paths on Ubuntu 24.04.
- [x] Provide an [Android preview](android/README.md) for arm64 and x86-64. Create, list, test and extract archives using the system document picker. Check a QFold round trip on an Android 15 x86-64 emulator and exchange files with desktop builds.

### After 0.8.0 · December 16

- [x] Check the released [AppImage CLI](packaging/linux/README.md#large-files-and-storage-failures) on a second Linux distribution. In an isolated Debian 13.8 userspace under WSL 2, the extraction fallback restored 4,097 MiB byte for byte. Creation and extraction both recovered after space ran out on a bounded 8 MiB volume. The low-space checks passed on Ubuntu too.
- [x] Add Android cancellation, a free-space check before staging, extraction limits and cleanup of abandoned private job folders. The [Android 15 emulator](android/README.md#android-15-emulator-results) passed cancellation, process interruption, oversized input rejection and retry. Windows restored all 192 MiB from the new Android QFold archive. These changes are in development and the published 0.8.0 preview remains unchanged.
- [x] [Detect delayed Android write failures](android/README.md#full-sd-card-and-interrupted-export). A 256 MiB virtual SD card reproduced a false success on a truncated archive. The updated app rejected the failed write, then successfully exported all 128 MiB after space was freed. A separate interrupted 4,097 MiB extraction recovered to a fresh directory and matched every byte on Android 15 x86-64.
- Tests on a physical ARM64 phone and with cloud document providers moved to [open work](#open-work).
- The mounted AppImage and desktop graphics on a native second distribution moved to [open work](#open-work).

### Decoder profile

[Eight samples](benchmarks/ppmd-080/README.md) covered XML and seven source archives. All 168 decodes matched. More than 99% of current model time went into decoding and final validation. Reusing a 16 MiB model helped in a steady-state test but holds that memory between jobs. That run left the reader unchanged. A second-machine comparison is still open.

- [x] [Measure PPMd reuse inside a single extraction](benchmarks/ppmd-reuse/README.md). Keep a decoder only for adjacent serial PPMd frames or one dedicated compact-batch worker. Clear it at codec and job boundaries. Preserve stream termination, output size and CRC checks. All 756 restores passed. In the final run the one-thread bundle took 3.0% less time. Eight-thread Calgary used 2.44 MiB more memory and took 1.3% longer. Single-frame extraction remains behind 7-Zip.
- [x] [Retest Calgary on identical archives](benchmarks/compact-081/README.md). Releasing a model before much smaller jobs reduced median peak working set from 28.82 to 27.11 MiB in the pooled comparison. The original 1.3% time regression varied across passes. The new reader tied the reuse build on time and used 0.59 MiB more than the pre-reuse build.
- [x] [Compare one-thread extraction with solid 7z](benchmarks/single-restore/README.md) with and without a size allowance. Standard Small won 10 of 23 on time. The optional 25% payload budget won 22 of 23 on time at 9.2% more total space than Small. With eight threads on Calgary it took 19.58 ms against 33.98 ms for 7-Zip at 4.8% more space. On repeat both configurations beat 7z on time and size together for eight inputs.
- [x] [Search eight PPMd entries at once](benchmarks/ppmd-search/README.md). Decoding took 6.5% less time over 216 blocks and whole Small archives opened about 4% faster at the same memory. Archives did not change. 84,019 damaged streams behaved the same in the old and new decoder.
- Existing one-frame PPMd streams and creation memory on large multi-frame jobs moved to [open work](#open-work).
- Repeating compact PPMd extraction on another host moved to [open work](#open-work).

### Additional workloads

- [x] Compare SQLite 3.49.1 C source with the same file in a Deflate ZIP. Record [source and tool hashes](benchmarks/workloads-080/manifest.json). QFold led the source savings rate at 298.25 MiB/s. All 15 methods expanded the ZIP.
- [x] [Measure 1,021 small files and January 2024 NYC yellow taxi Parquet](benchmarks/workloads-080/RESULTS.md) separately from the four public corpora. All 240 trials passed path and byte checks, including 60 warmups. QFold led small-file savings rate and full extraction. TAR + Zstd led Parquet savings rate. Standalone 7-Zip produced the smallest archives on both.
- [x] [Release unreachable v6 patch history](benchmarks/history-080/README.md). On the same archive with eight threads, automatic Parquet extraction fell from 47.93 to 31.89 MiB and 28.63 to 27.36 ms. Repeated with a locally rebuilt baseline, two compressible controls and deterministic noise. All 336 restores matched, including 48 warmups. One-thread times varied.
- Creation memory on high-entropy data moved to [open work](#open-work). Parquet used 106.45 MiB to create while saving only 0.31%.

## 0.7.0 release

The published 0.6.0 binaries are the baseline. Keep v6 Balanced as the default. Measure existing archives separately from new ones, verify every restore and record size, elapsed time and peak working set. Compare v7 recovery with the previous lab on identical retained pairs.

### Desktop workflow

- [x] Show a success dialog for a manual archive test. Cancelled and failed tests keep their existing status or error instead.
- [x] Preview time and possible space savings before creation. Sample at most 2 MiB using the selected codec. No temporary archive, password request or checkpoint writes.
- [x] Show speed, phase ETA, elapsed time and progress in Jobs. Add a hold for subsequent work and single-attempt retry with original settings and fresh credentials.
- [x] Offer QuarkFold in Windows Open with. Verified the shell recommendation for 39 suffixes, including 10 used by compound TAR names. Isolated register and unregister tests preserved other handlers and file defaults.

Windows passed 197 workspace tests, including 53 desktop tests. Exercised the dashboard at 830 × 480 in both themes, retry with missing and occupied paths, a fresh password prompt and the success dialog with valid, cancelled and damaged archives. All 13 writable formats passed the in-memory sample test.

### Full extraction, single streams and memory

[Reader code](https://github.com/La2o/QuarkFold/commit/a76ca3399bff1ebf5a4e18d1a02f95c35055cc6d) · [Benchmarks](benchmarks/full-070/README.md) · [Workflow](https://github.com/La2o/QuarkFold/actions/runs/49610900665)

| Work | Result |
| --- | --- |
| [Full extraction](benchmarks/full-070/RESULTS.md#full-extraction) | Small kept identical archive bytes and lowered peak working set on all five local collections. Silesia took 1.031 s versus 1.196 s previously and 1.093 s for solid 7z. The other four archives were smaller than 7z and slower to extract. On the [hosted Windows runner](benchmarks/full-070/README.md#second-windows-machine), 7-Zip won Silesia and Small won the office file. |
| [Single streams](benchmarks/full-070/README.md#single-streams-and-thread-counts) | Small won size on 21 of 23 one-frame inputs. It won speed on nine in the first run and ten on repeat. All speed wins used LZMA. PPMd remains the biggest gap. |
| [Memory](benchmarks/full-070/RESULTS.md#bundle-and-selected-naga-file) | Selected Naga fell from 41.88 to 25.61 MiB at automatic settings with a 1.64 ms cost. The 64 MiB series confirmed the saving. |
| [V7](QFOLD-V7.md#combined-build-repeat) | Reusing the patch decoder and buffering up to 512 KiB of out-of-order results avoided output rereads on all ten real patches. The combined build reduced median time by 17.8% and peak memory by 11.1%. Standalone v6 remained faster on nine. |
| Compatibility | Windows passed 192 workspace tests, both optional external 7-Zip tests, 31 lab tests and 11 Python harness tests. CLI compatibility and archive exchange with Ubuntu passed. |

The [Windows placement change](https://github.com/La2o/QuarkFold/commit/2a94242016439618027b1a559a79066308e6debe) remembers the last normal rectangle and maximized state. Windows passed 50 app tests and local close-and-reopen checks after moving, maximizing and minimizing. A test with out-of-range coordinates returned the window to a visible display. The [Windows installer checks](https://github.com/La2o/QuarkFold/actions/runs/49615637379/job/152796691851) and [Apple Silicon tests](https://github.com/La2o/QuarkFold/actions/runs/49618864305) passed. Physical monitor disconnection is still untested.

This pass includes 3,116 verified timed trials across 1,782 local v6 measurements, 650 v7 recovery measurements and 684 Windows runner controls including the [second run](benchmarks/full-070/RESULTS.md#hosted-windows-repeat). Warmups are excluded.

### Selected extraction and patch recovery

The earlier [development reader](https://github.com/La2o/QuarkFold/commit/5b81aa7d43f1b7262e036d19efd848a5bfa0294f) keeps v6 Balanced as the default. The local extraction tests compare the preceding development build with the new one. The hosted Windows control uses 0.6.0 as its baseline.

| Work | Result |
| --- | --- |
| [Small extraction](benchmarks/selection-070/README.md) | Extracting one file at a time from Silesia took less time for all twelve members. The median reduction was 42.3%. The highest per-file median peak rose from 30.04 to 88.48 MiB. With the 64 MiB worker target, time fell 37.7% and the highest median peak was 47.29 MiB. |
| [Solid and non-solid comparison](benchmarks/selection-070/RESULTS.md) | The QFold archive used 46,085,463 bytes. It beat solid 7z on time for 11 of 12 selections and non-solid 7z for 5 of 12. Both 7z archives were larger. Extracting single-stream packages remains a bottleneck. |
| [V7 recovery](QFOLD-V7.md#reading-nearby-references-in-target-order) | The 96 MiB scatter case took 27.3% less time and used 2 MiB more memory. A repeat measured 27.9% less time. Nine real patches avoided rereading output. The ten real patches showed little change in median time. Standalone v6 was faster on every patch target. Keep v7 in the lab. |
| Correctness | 190 Windows workspace tests, 30 lab tests, 11 benchmark checks, formatting, Clippy and CLI compatibility passed. [Windows and Ubuntu](benchmarks/selection-070/README.md#cross-platform-check) produced identical archives and patches and restored each other's files. |
| Hosted validation | [Native Apple silicon](https://github.com/La2o/QuarkFold/actions/runs/49601339619/job/152745199370) passed 217 tests and CLI compatibility. [Windows, Linux and Zarr passed](https://github.com/La2o/QuarkFold/actions/runs/49601339619), including the Windows installer and Explorer tests. |

This pass adds **2,566 verified timed restores** across 1,392 local v6 measurements, two sets of 416 v7 measurements and 342 [hosted full-extraction controls](benchmarks/selection-070/README.md#full-extraction-on-hosted-windows). Warmups and removed prototypes are excluded.

### Earlier memory and package trials

| Priority | Work | Progress |
| --- | --- | --- |
| 1 | Small extraction | [Measured 12 more packages](benchmarks/compact-070/README.md#twelve-additional-package-inputs). Small beat solid 7z level 9 for size on 11 but for restore time on only one. Balanced restored all 12 faster and cost 33% more total space. |
| 2 | Memory | [Limit concurrent PPMd models by estimated work](benchmarks/compact-070/SCHEDULING.md). On this PC, automatic extraction fell from 90.50 to 58.21 MiB for Canterbury and 106.36 to 74.62 MiB for Calgary compared with 0.6.0. On four compact samples, immediate extraction peaked near 72 MiB for both readers in the [first hosted run](benchmarks/compact-070/RESULTS.md#hosted-windows). The [repeat](benchmarks/compact-070/RESULTS.md#hosted-windows-repeat) showed a median drop from 114 to 72 MiB. |
| 3 | Two-version recovery | [Schedule patch writes and overlap verification](QFOLD-V7.md#overlapping-base-verification). Against the earlier cache, all ten real patches recovered faster. Median per-pair time fell 17.7% and peak memory fell 16.1%. Full v6 remained faster. A 96 MiB permutation regressed 12.4% against the cache. Keep v7 in the lab. |
| 4 | Adaptive splitting | [One boundary at a time](benchmarks/v6-split/README.md#individual-boundary-follow-up) saved 0.12% across seven public inputs and slowed creation. [Repeating on the twelve packages](benchmarks/v6-split/README.md#package-boundaries) saved just 518 bytes. Keep the standard writer unchanged. |
| 5 | Monitor changes | One display is active. The physical multi-monitor check remains open. |
| 6 | Updates | The live service and 0.6.0 package verification checks passed. Use 0.6.0 as the baseline for the 0.7.0 live upgrade check. |
| 7 | Validation | 188 workspace tests, 28 lab tests and ten harness checks passed locally, along with compatibility, formatting and Clippy. Three optional engine tests passed, including solid 7z and password interoperability. The [Windows and Ubuntu exchange](benchmarks/compact-070/README.md#cross-platform-recovery) passed in both directions. [Windows, Linux and Zarr passed](https://github.com/La2o/QuarkFold/actions/runs/49578492946). [Intel macOS passed 213 workspace and lab tests](https://github.com/La2o/QuarkFold/actions/runs/49585543710). The CLI and desktop cross-builds passed Apple silicon architecture and code-signature checks. GitHub cancelled the native arm64 job after repeated capacity shortages. |

This pass added **4,388 verified timed trials**. The [main tables](benchmarks/compact-070/RESULTS.md) cover 2,874, including 684 across the [first Windows job](https://github.com/La2o/QuarkFold/actions/runs/49575068888/job/152650752093) and [repeat](https://github.com/La2o/QuarkFold/actions/runs/49578492946/job/152663053656). The development scheduler added 360, the split studies 452 and the three v7 comparisons 702. Warmups and the initial pass below are excluded.

### Initial checks

| Priority | Work | Progress |
| --- | --- | --- |
| 1 | Small extraction | [Six rounds locally and three on hosted Windows](benchmarks/restore-070/RESULTS.md). The candidate beat solid 7z on the office sample on both machines. 7z won on full Silesia at all budgets on the hosted runner. |
| 2 | Memory | Bound simultaneous PPMd models. In six rotated rounds, automatic peak memory fell from 90 to 74 MiB on Canterbury and 106 to 75 MiB on Calgary. [Timing and memory together](benchmarks/restore-070/README.md). |
| 3 | Two-version recovery | [All ten real patches](QFOLD-V7.md#recovering-two-versions-with-a-bounded-cache) recovered faster. Median time fell 20.6% and median peak memory grew by 1.7 MiB. The eleven pairs and a 36 MiB spill case passed 216 timed restores. Standalone v6 remained faster. |
| 4 | Adaptive splitting | [Tested four layouts](benchmarks/v6-split/README.md) against their originals. Only the synthetic change in content saved bytes. Kept splitting out of the standard writer. |
| 5 | Monitor changes | Tested status link visibility and clicks, queue controls and editing in both themes. The update test simulates 100–200% scaling and windows on both sides of the primary screen. Only one physical monitor was active. |
| 6 | Updates | Verified the published 0.6.0 installer download, rejected a downgrade and [tested the setup handoff](https://github.com/La2o/QuarkFold/actions/runs/49566234717) from 0.6.0. The [live upgrade](packaging/windows/UPDATES.md#checking-a-release-upgrade) is scheduled for 0.7.0 publication. |
| 7 | Validation | Passed 186 Windows workspace tests, 24 lab tests, nine harness tests, compatibility, formatting and Clippy. [Windows, Linux, macOS and Zarr passed](https://github.com/La2o/QuarkFold/actions/runs/49566234717). [1,983 verified timed trials](benchmarks/restore-070/README.md) including 360 repeat restores. At 64 MiB the candidate won all 30 pairs on each of Calgary and Canterbury. Automatic times were mixed. |

## 0.6.0

Keep v6 as the default. Use the published 0.5.0 binaries for comparisons. Only count a restore after checking all paths and bytes. Report creation time, extraction time, peak memory and size together.

| Priority | Work | Acceptance check | Status |
| --- | --- | --- | --- |
| 1 | V6 extraction | Compare identical Small and Balanced archives against 0.5.0. Include 7-Zip for Small. | [First comparison](benchmarks/v6-restore-060/README.md) and [repeat at three budgets](benchmarks/v6-followup/README.md). |
| 2 | Memory | Measure peak working set at multiple budgets and avoid regressions on large archives. | Release model reservations as workers finish. Compare memory and speed together at 64, automatic and 256 MiB. |
| 3 | Adaptive compression | Evaluate block encodings on measured inputs and preserve the v6 wire format. | Small now stops losing encoders early. Same sizes on all nine paired cases. |
| 4 | Large files | Check sustained throughput, bounded memory and exact restores on sparse and mixed data. | Byte checks passed on mixed data, 1 GiB sparse and a [50 GiB interrupted backup](benchmarks/v6-development/README.md#restart-after-forced-interruption). Full 200 GiB sparse restore also verified. |
| 5 | Pause and resume | Park active jobs, cancel while paused and resume interrupted creation safely. | Implemented pause, cancel and restart with opt-in unencrypted v6 checkpoints. Source files are reread. |
| 6 | Archive editing | Add, remove and rename members, preserving the original on failure. | Implemented for ZIP, 7z and QFold. Rebuild to a new verified archive. Protected edits use the CLI. |
| 7 | Background jobs | Queue multiple jobs and control each job without losing errors. | Implemented a session queue for creation, with per-job results and delayed password entry. |
| 8 | Desktop | Expose progress and queue controls in both themes at compact sizes. | Both themes passed simulated scale changes between 100% and 200%. One physical display was available. |
| 9 | Independent benchmarks | Compare the release and new code with rotated run order and held-out data. | [Local paired trials](benchmarks/v6-development/README.md) include held-out Python source. External replication remains open. |

### Latest validation

- [x] Windows x64 passed 177 workspace tests, 20 lab tests and three optional engine tests. Formatting, Clippy, the nine benchmark harness checks, archive compatibility, local installer compilation and the Explorer command smoke test passed. The live update check was skipped.
- [x] Replace a timing-dependent edit cancellation test after the first hosted Windows attempt. Recheck paused close 15 times locally and cancel after staging ZIP, 7z and QFold before publication.
- [x] [Repeat 954 additional archive trials](benchmarks/v6-followup/EXTENDED.md) across public data, preset sweeps, individual files and synthetic cases. Publish the raw rows and the complete method lists.
- [x] Ubuntu 24.04 on WSL 2 passed all seven operations tests, a real process-interruption test, CLI compatibility and Clippy. The hosted macOS, Linux and Zarr checks passed.
- [x] [Repeat existing-archive extraction](benchmarks/v6-followup/README.md#paired-creation-and-extraction) with 12 rotated rounds. The slowdown seen in some immediate post-create reads was inconsistent on existing files.

### First 0.6.0 pass

- [x] Windows x64 and Ubuntu 24.04 under WSL 2 each passed the release workspace suite (171 tests), 6 v6 lab tests and 12 v7 lab tests. Both passed Clippy with warnings denied. Windows also passed the three optional engine tests, formatting and the Zarr crate build check. The live update service check was skipped.
- [x] Run the CLI compatibility script on Windows and Linux. Windows additionally checked the previous readers. Version 0.4.0 reads v2/v5 and rejects v6 as expected. Version 0.5.0 extracted checkpointed and edited v6 archives byte for byte.
- [x] Preserve both [initial and isolated paired results](benchmarks/v6-development/README.md). Small creation on the held-out Python sources was essentially tied in the isolated run. All nine archive sizes matched across versions.

### 0.6.0 release checks

- [x] Add click-to-install updates for standard Windows x64 installations. Require a newer stable GitHub release, exact assets, size, SHA-256 and a pinned P-256 signature. Exercise the setup handoff and relaunch on the disposable Windows runner.
- [x] Refill idle decoder workers for frames from 256 KiB up to 1 MiB. In two alternating Windows trials, Calgary Small extraction improved by 26–29% at 64 MiB and 7–8% at automatic settings. Automatic peak memory rose from 89 to 106 MiB. Canterbury showed no clear gain. [First trial](benchmarks/v6-followup/refill-12.csv) · [Repeat](benchmarks/v6-followup/refill-16.csv). Each trial compares the preceding development decoder (reference) with the refill change (two) on identical existing archives. Zero denotes automatic. Times include process launch and disk I/O.

- [x] Interrupt a 50 GiB non-sparse synthetic backup, restart with verified frames, compare all 51 restored files byte for byte and check scratch space.
- [x] Add automatic cleanup for creation and checkpoint writes on Windows and Linux when supported. Force-stop the writer on both operating systems and verify no abandoned stages, no partial destination, and no change to another file. Named temporary files remain the fallback.
- [x] Repeat Small restores at 64, automatic and 256 MiB on four local inputs. At 256 MiB, v6 restored Silesia in 916 ms vs 1,081 ms for 7-Zip. 7-Zip was faster in the other eleven local cases.
- [x] Simulate mixed-DPI transitions in both themes, close with jobs waiting and cancel during editing. Confirm before polling the queue, then let workers clean up.
- Physical monitor transitions on a multi-display system moved to [open work](#open-work).
- [x] [Hosted checks passed](https://github.com/La2o/QuarkFold/actions/runs/49458558937) on macOS, Linux, Windows and Zarr. In a clean Windows runner, install the hash-verified 0.5.0 predecessor, upgrade to the development build, check Explorer registration and multi-selection, reinstall with menus off and on, and uninstall. The installed release on the development machine was unchanged.
- [x] [Second-machine restore check](benchmarks/v6-followup/README.md#hosted-windows-check). Silesia medians beat 0.5.0 at all three budgets. 7-Zip was quicker at all three on that host.

## V7 research

Keep prototypes isolated from the archive writer and from private research. Check exact restoration before evaluating savings. Include all required dictionary bytes and identify any base file needed for a restore.

- [x] [Test distant reuse and base-dependent incremental changes](QFOLD-V7.md). A synthetic distant repeat shrank by 15.9%. The incremental example needs its original 8 MiB base.
- [x] Measure trained dictionaries and executable, SQLite and 16-bit raster filters. Revision 2 improved the lab results. V6 still won size and creation on all three profile inputs.
- [x] [Compare the zero-page compactor including transfers](benchmarks/v6-development/README.md#gpu-decision). CPU won on the test machine.
- [x] [Compare five real package updates](QFOLD-V7.md#public-package-updates). Four incremental transfers beat full v6. All five need more storage when the retained base is included.
- [x] [Compare CLI and desktop binaries](QFOLD-V7.md#binary-updates-across-two-builds) across Windows, Ubuntu and macOS builds. All six dictionary updates saved transfer bytes. All six standalone v6 copies saved total storage.
- [x] [Keep two versions with a compressed base](QFOLD-V7.md#retaining-two-versions). Ten pairs saved 40.7–48.4% of storage. Restoring the newest version was slower on all eleven.
- [x] [Review recovery and reader requirements](QFOLD-V7.md#reader-and-recovery-review). Keep v7 isolated. Standalone v6 still wins on all five package targets.

- [x] [Pick the smaller verified representation](benchmarks/v7-retention/results.csv) and reject missing, incorrect and corrupt bases. Keeping two versions saved 42.1% overall on eleven pairs, including each compressed base.

## Next checks

- [x] [Native Apple silicon validation](https://github.com/La2o/QuarkFold/actions/runs/49601339619/job/152745199370) passed on macOS 26 ARM64 with 217 tests and CLI archive compatibility.

- The live in-app upgrade from 0.6.0 moved to [open work](#open-work) as a check of the next release.
- [x] Recheck Small memory use and restore speed at three budgets on a [second Windows machine](benchmarks/restore-070/RESULTS.md#small-restores-on-hosted-windows).
- [x] [Compare immediate and existing restores](benchmarks/compact-070/README.md) on twelve compact collections across two PCs. All archive hashes matched. The local memory gains depended on the host.
- [x] [Parallelize complete independent frames inside a selection](benchmarks/selection-070/README.md). Verify encrypted recovery, a damaged second frame, 64 MiB and automatic worker targets. Include both 7z layouts.
- [x] Improve [LZMA package extraction](benchmarks/full-070/README.md#single-streams-and-thread-counts) while preserving the exact Small archive bytes.
- Profiling PPMd decoding on the one-frame XML and source samples moved to [open work](#open-work).
- The remaining full-archive gap at one thread and lower memory budgets moved to [open work](#open-work).
- [x] Reduce peak memory for a [short final PPMd frame](benchmarks/full-070/RESULTS.md#bundle-and-selected-naga-file). Recheck Naga at automatic and 64 MiB settings.
- [x] Reduce extra restore time and base scratch writes with a bounded v7 cache. [Results](QFOLD-V7.md#recovering-two-versions-with-a-bounded-cache).
- [x] [Measure the cost of rereading large bases](QFOLD-V7.md#scheduled-recovery-from-a-single-base-pass). Eligible patches avoid a separate raw base file and still verify both digests.
- [x] [Reduce the cost of scattered output in v7](QFOLD-V7.md#reading-nearby-references-in-target-order). Retest the 96 MiB permutation alongside ten real patches and standalone v6.
- [x] [Resume output verification after gaps close](QFOLD-V7.md#hashing-completed-output-ranges) without adding another full-size scratch file. In [486 timed restores](benchmarks/v7-prefix/RESULTS.md), the 96 MiB permutation needed 88,064,207 reread bytes, down 4.53%. The grouped 64 MiB move needed 22.47% fewer. The 36 MiB case was unchanged. Standalone v6 still restored nine of ten real patch targets faster on repeat.
- [x] [Read a short moved tail ahead](QFOLD-V7.md#reading-a-short-moved-tail-ahead). The 36 MiB move avoided all 33,552,694 staging reread bytes at the cost of reading 4,210,688 extra base payload bytes. [Ten patch targets](benchmarks/v7-rotation/RESULTS.md) recovered faster with the ordered write pipeline, with a median 13.2% time reduction and 1.09 MiB more peak memory.
- The v7 recovery gap to standalone v6 on nine of ten real patch targets moved to [open work](#open-work). The latest ordered pipeline improved both larger synthetic moves but v6 retained its lead.

## 0.5.0 history

| Order | Work | Acceptance check | Status |
| --- | --- | --- | --- |
| 1 | Extraction speed | Compare Small on identical archives, aim to beat solid 7z level 9 while retaining the size advantage. | Faster, 7z goal open |
| 2 | Memory | Bound decoder work by the memory setting and measure peak memory at multiple budgets. | Worker limits measured |
| 3 | Independent benchmarks | Freeze inputs outside the tuning set. Rotate run order, verify restores and report losses alongside wins. | Measured locally |
| 4 | Adaptive compression | Choose codecs by block content. Check speed, archive size and reversibility on varied inputs. | Verified on four inputs |
| 5 | Large files | Improve the 50–200 GB path. Measure throughput and check memory scaling. | Sparse 1–200 GiB measured |
| 6 | Reliability | Test damaged data and interruptions. Preserve original data and allow a clean retry. | Recovery and retry verified |
| 7 | GPU | Measure end-to-end costs including transfers. Keep CPU fallback unless acceleration pays off. | CPU retained for sparse pages |
| 8 | Interface | Improve progress and operation feedback in both themes. | Both themes checked |

## 0.5.0 release checks

- [x] Assign v6 the `QFAR` version 6 header. Keep indexed preview archives readable. Offer v5 explicitly in Add, Compare and the CLI.
- [x] Verify v1 through v6 fixtures on Windows. Confirm that 0.4.0 restores the candidate's v5 outputs and rejects v6.
- [x] Build the desktop and CLI from `1ef76f8` on Ubuntu 24.04 LTS x86-64 under WSL 2. All 153 standard workspace tests and six codec example tests passed, along with formatting, Clippy and the CLI compatibility script. Four optional workspace tests were skipped.
- [x] Exchange v5, v6 Balanced and v6 Small archives between Windows and Ubuntu under WSL 2. All six full restores matched the original paths and bytes, including an Arabic filename and an empty directory. Each selective restore returned just the requested copy and its parent directories.
- [x] [Windows, Linux, macOS and Zarr passed](https://github.com/La2o/QuarkFold/actions/runs/49441542281), including installation and uninstallation on Windows.
- [x] Check encrypted and selective restores, malformed archives and failed writes on Windows. [Reader compatibility results](benchmarks/v6-roadmap/README.md#reader-compatibility).
- [x] [Hosted comparisons](https://github.com/La2o/QuarkFold/actions/runs/49441542255) verified 432 restores. [Release 0.5.0](https://github.com/La2o/QuarkFold/releases/tag/v0.5.0) shipped from `dcb5ca4`.

## Work log

Starting point on 2026-12-15 is `26d95f0`. [Previous measurements](benchmarks/v6-tuning/README.md) show four Small size wins and four extraction losses against 7-Zip and RAR. These inputs were used for tuning.

### 1–3. Decode speed, memory and held-out inputs

- [x] Replaced the fixed three-frame Small queue. Verified full extraction with four rotated runs per method. At 256 MiB, median time fell 20–44% on four corpora. The wider queue raised peak RAM. 7-Zip still extracted faster on all four.
- [x] Budgeted model and frame allocations. At 64 MiB the largest measured median peak was 56.05 MiB. Silesia took 4.62 s versus 1.27 s at 256 MiB. Process memory is a separate measurement.
- [x] Froze CPython release notes, a Windows DLL, a pip wheel and SQLite C source before changing encoder selection. [Tables and raw results](benchmarks/v6-roadmap/README.md).
- [x] [Compare PPMd-heavy and other files with 2 and 4 MiB frame caps](benchmarks/v6-followup/README.md#small-frame-and-model-trial). Smaller frames helped extraction but increased size on two inputs. Keep the current frame policy.
- [x] Test adaptive splitting with a [size guard](benchmarks/v6-split/README.md). The three public archives all grew, so the guard preferred the existing layout.
- The remaining extraction gap on smaller collections moved to [open work](#open-work).

### 4–6. Encoding, large files and resilience

- [x] Compare numeric rows, compressed rows and four-symbol runs against LZMA, PPMd and their transforms in Small. Existing v6 tags suffice. The reader remains compatible with earlier indexed streams.
- [x] For long uniform runs, reuse a worker slot's verified fill result when length and every byte match. Test changed tails, changed fills and different lengths.
- [x] Extend QFR recovery to restore hash-confirmed all-zero chunks without using up stripe parity. One additional unknown chunk per stripe is still the maximum. Preserve the source and reject two unknown losses.
- [x] Verify cancellation while draining output and cleanup after a partial staged extraction. Check a retry to the same path. Hard power-loss recovery remains separate.
- [x] [Encoder checks](benchmarks/v6-roadmap/TABLES.md#small-encoder-regression-checks) covered numeric telemetry, a four-symbol file, a mixed archive and a constant file. The updated writer reduced size by 13.3% on telemetry and 2.6% on the four-symbol file. Creation was slightly slower on telemetry and Canterbury.
- [x] [Sparse scale checks](benchmarks/v6-roadmap/TABLES.md#balanced-on-synthetic-sparse-files) included byte comparisons at 1 and 50 GiB. The 200 GiB archives matched the baseline byte for byte and passed integrity testing. Peak creation memory stayed around 62–64 MiB. Throughput at 200 GiB was effectively unchanged.
- [x] Verify the 50 GiB non-sparse restart workload and [compare a 200 GiB sparse restore byte for byte](benchmarks/v6-followup/README.md). Include a separate password overhead trial.

### 7–8. Hardware and desktop feedback

- [x] Rebuilt and reran the [D3D11 probe](benchmarks/v6-roadmap/gpu/README.md) with nine measured rounds on a GeForce RTX 4090. The CPU won all four page-compaction comparisons with transfers included. Keep the CPU path. Reconsider GPU offload for workloads with much more computation per byte or data already in GPU memory.
- [x] Show remaining bytes in the current phase, elapsed time since the last progress change after five seconds, cancellation status and worker-memory guidance. File changes and archive writes reset the inactivity timer.
- [x] Check the progress panel at 830 × 480 in both themes and the activity timer with synthetic progress events.

## Windows validation before switching the default

- [x] Run 152 hybrid tests plus the optional in-memory, solid 7z and password interoperability tests. Confirm that the new Small archives still open with the previous Small reader. The live update service check was outside this pass.
- [x] Regenerate tables from the raw measurements and run all nine benchmark checks. Include the [CPU-only probe](benchmarks/v6-roadmap/gpu/README.md) as a fallback check.
- [x] Build both configurations in release mode. Pass 136 standard tests, including restoration of v1 through v5 archives, both Clippy checks and formatting.

## Windows 0.5.0 candidate

- [x] Run 153 workspace tests, three additional engine tests, six single-stream example tests, and nine benchmark tests. Check formatting, workspace and Zarr Clippy, and the portable CLI. The live update check was skipped.
- [x] Run `python -B scripts/qfold_compat.py --previous PATH_TO_0.4.0_CLI`. Verify default, Small, v5, --indexed and legacy output. Restore four older indexed preview archives and compare paths and bytes. Check a 1 GiB sparse restore. Verify all 125 trials in the v5 regression suite against 0.4.0. Adaptive v5 matched the previous writer's size on all five datasets.
- [x] Compare Balanced on the same four inputs with four alternating runs per version. The Windows x64 CLI used default settings, adding only `--v5` for compatibility. Each of the 32 restores matched all original file paths and bytes. [Raw measurements](benchmarks/v6-roadmap/candidate-balanced.csv) include process startup and disk I/O. These are local checks on familiar inputs. Small timing differences may be noise.

| Corpus | v5 bytes | v6 bytes | v5 create / restore (ms) | v6 create / restore (ms) |
|---|---:|---:|---:|---:|
| Canterbury | 630,019 | 630,019 | 12.52 / 9.73 | 12.00 / 9.88 |
| Calgary | 1,045,720 | 1,045,720 | 14.11 / 12.19 | 14.23 / 12.13 |
| Large Corpus | 3,111,675 | 2,888,853 | 22.70 / 12.65 | 21.38 / 10.85 |
| Silesia | 63,591,101 | 62,961,387 | 123.78 / 83.50 | 120.06 / 73.71 |

Times are medians. Silesia restored faster with v6, while median peak working set during extraction rose from 39.7 to 50.9 MiB. Check memory on other machines before release.

## Follow-up from 0.5.0

See the [0.6.0 follow-up](benchmarks/v6-followup/README.md) for paired creation, separate reads of old archives, memory targets, password overhead and comparisons with other archivers.
