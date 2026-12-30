# QuarkFold user guide

[Downloads](README.md#downloads) · [Desktop walkthrough](docs/desktop/README.md) · [CLI](#command-line) · [Formats](#formats) · [QFold compatibility](#quarkfold-archives) · [Building from source](#development)

This guide follows the development branch. See the [release notes](https://github.com/La2o/QuarkFold/releases) for the features in each published version.

## Working with archives

### Recommended creation settings

Choosing a format resets its preset and shows the encoder setting. Click **Reset** after an override to restore the recommendation. The CLI uses the same defaults for explicit outputs. Run `quarkfold formats` to inspect them or use `--preset fast|balanced|small` to override. **Compare formats** has its own preset and starts on Balanced for every tunable writer.

| Format | Initial setting | Tradeoff |
|---|---|---|
| QFold v6 | Balanced, adaptive matching | Reuses recent blocks and shared file sections. |
| ZIP | Balanced, Deflate 6 | Stores files that do not shrink. Above 2 MiB, three short samples decide that before the work. |
| 7Z | Small size, solid LZMA2 6 | Files can share compression history. Choose Balanced for independent access. |
| TAR + Zstandard | Balanced, level 3 | Can use several threads for large inputs. |
| TAR + Gzip or Brotli | Balanced, Deflate 6 or Brotli quality 5 | Avoids the much slower high settings. Gzip can use several threads. |
| TAR + Bzip2 | Balanced, 600 kB blocks | Uses less block memory than the 900 kB setting. |
| TAR + XZ, LZMA or Lzip | Balanced, preset 5 | Smaller dictionary than preset 7. |
| TAR, TAR + LZ4 or Snappy | Fixed | Plain TAR groups files. LZ4 and Snappy favor speed. |

### Compare once, save your choice

QuarkFold creates and tests ZIP, Zstandard, LZ4, Gzip, Brotli, Snappy and indexed QFold v6. Green checks mark the smallest result and fastest times. The two save actions use the tested copies directly, so you avoid a second compression pass.

**Create ms** and **Test ms** show elapsed time beside each speed in MiB/s. Test verifies the archive without writing a restored directory. Both use the original size. **Saved MiB/s** counts only the space saved per second of creation. For example, creating a 40 MiB archive from 100 MiB in two seconds processes 50 MiB/s and saves 30 MiB/s. **Copy results** includes all three rates.

- **Save the smallest** when space matters. The blue button shows the smallest archive’s extension.
- **Save ZIP** for wider compatibility. The button shows the extra space it costs and disappears if ZIP already wins.

Keep the inputs unchanged during the run. Allow temporary space for up to two archives. Closing the results discards the temporary copies.

Check **Include 7Z, XZ and Bzip2** to compare ten formats. QFold uses the current stable writer automatically. The extra trials can take considerably longer. Set a part size in the results to see how many pieces the smallest archive and ZIP would need. Save your choice, then use **File tools → Split / Join** with the same limit.

### A separate archive for each item

Select two or more files or folders, press **Add** and tick **A separate archive for each item**. Each one gets an archive of its own, all in the folder that you choose: `photos` becomes `photos.qfold` and `report.pdf` becomes `report.pdf.qfold`. A number is added to a taken name. A folder and something inside it count once. The archives cannot go into one of the selected folders.

The archives wait under **Jobs** as one group. One failure does not stop the others. **Cancel all** ends the group and keeps the finished archives. With a password you type it twice for the whole group, and every archive gets it.

### Add repair data to an archive

Tick **Add repair data** when you create an archive. QuarkFold then saves a second file beside it, for example `photos.qfold.qfr`. If parts of the archive go bad, this file can bring them back. The tick is off each time. The archive itself does not change, so a ZIP still opens in every other program.

- **Normal** adds about 3% and repairs one damaged stretch of up to 2.5% of the archive or a few separate spots. The smallest file has 21 KB.
- **Strong** adds about 10% and repairs up to 9% in one stretch. The smallest file has 37 KB.

Keep the `.qfr` file. Beside the archive the app finds it by itself. A copy on another drive also helps if the first drive goes bad. If you rename or move the archive, do the same with its `.qfr` file.

**When an archive is damaged** · If a test or an extraction fails and the repair file lies beside the archive, the error window has a **Check for damage** button. It only reads. If a repair is possible, **Save a repaired copy** saves for example `photos - repaired.qfold` in the same folder and tests it. The damaged archive stays as it is.

**When you change an archive** · QuarkFold makes its repair file again, which takes a little longer. **Undo** brings back both files. If another program changes the archive, the old repair file no longer fits. Make a new one under **File tools → Recovery**.

Repair data does not replace a second copy of your files. It cannot help if the drive or the archive is lost, if more is damaged than it covers, or if bytes were inserted or removed in the middle. If the archive has no password, parts of its content can be read from the repair file. [Details and the command line](#recovery-records)

### Change files inside an archive

In the desktop app, open a `.qfold`, ZIP or 7Z archive. Select files or folders and press **Delete** or **F2**, or right-click them. Drop files onto a folder to add them. **Edit archive…** opens one window for adding, renaming and deleting. Save one kind of change before you choose another. **Save changes** alters the archive itself and keeps it open. **Save as new archive…** leaves the old one as it is. If a name is already taken, choose **Replace** or **Keep both**. RAR, CAB and TAR archives cannot be changed.

**Undo** brings back the version from before the last change. That version stays next to the archive, for example as `photos - before edit.qfold`. QuarkFold removes it at your next change, when you leave the archive and when you close the app. It stays if the edited archive is gone or another program changed it. It can also stay if the PC or the app stops unexpectedly.

ZIP, 7Z and older QFold archives are unpacked to temporary files while saving. For a protected archive these files are not encrypted, and the app says so before you save.

### Update a backup in the app

Open a current `.qfold` backup and click **Update…**. In a narrow window it is under **More**. Choose the folder that the backup was made from. QuarkFold lists new, changed and deleted files. Nothing is saved until you click **Update backup**.

Files with the same size and date count as unchanged. Deleted files stay in the backup. Tick **Also remove deleted files from the backup** to take them out. One exception: if a file now has the name of a deleted folder, the files of that folder leave the backup even without the tick. The list says so before you save. **Undo** works as after any other change. See the [command line](#update-a-backup) for the same job with more options.

### Extract here

Open an archive, or select one or more archives in a folder, and click **Extract here**. It starts at once and puts the files next to each archive.

- An archive with a single file or folder at the top puts that item there.
- An archive with several gets a new folder with the name of the archive.
- A taken name gets a number, such as `photos (2)`. Nothing is overwritten or merged.

In Explorer, right-click the archives and choose **QuarkFold → Extract here**. A small window shows the progress and closes by itself if everything went well. Otherwise it stays and says what happened. **Extract without links** and **Choose another folder…** appear there if they can help. If you cancel, the archive in progress leaves nothing behind and the finished ones stay. An archive with a password asks for it. **Skip this archive** goes on with the next one.

### Move the archive to the Recycle Bin afterwards

On Windows, the windows for extracting an archive and for extracting several have the tick **Move the archive to the Recycle Bin afterwards**. It is off each time. The archive goes to the Recycle Bin only if everything in it was extracted. It stays, and QuarkFold says why, if

- there was an error, you cancelled, chose only some of the files or left out links,
- the archive changed meanwhile, or another program or job uses it,
- it may be one part of a split archive,
- the drive has no Recycle Bin, as with network drives and most USB sticks, or the archive is too large for it.

QuarkFold never deletes the archive for good. Its `.qfr` file stays where it is. In a folder that OneDrive or a similar service keeps in sync, the archive also disappears from your other devices.

### Names in old archives

Many old ZIP, TAR and RAR 4 archives do not say which alphabet their names use. QuarkFold decides from all names of the archive together. If that was a guess, a line above the list says for example **Names read as Japanese (Shift_JIS).** Do the names look wrong? Click **Not right?** beside it and pick another reading. Each choice shows a real name from the archive. Choices that would give unsafe or equal names are grey.

The choice counts until you leave the archive. If you change the archive, the names are saved as they are shown, so check them first. Names that the archive marks as Unicode always stay as they are.

### Extract several archives

Select two or more archives in a folder, then click **Extract all**. Each archive gets its own new folder, next to the archive or in a folder that you choose. A number is added to a taken name, and nothing is overwritten. A password that worked is also tried on the other selected archives. **Skip this archive** leaves out one whose password you do not have. One failed archive does not stop the rest. A list at the end says what happened to each one.

### Preview pictures and text

Select a picture or a text file in an open archive. It appears beside the list, or below it in a narrow window. **Up** and **Down** move to the next file. Nothing is written to disk.

- Pictures: PNG, JPEG, BMP, GIF and WebP. Only the first picture of an animation is shown.
- Text: common text and code files in UTF-8, UTF-16 or Western European Windows text. Only the first 256 KiB are shown.
- Files over 32 MiB and pictures over 64 megapixels have no preview.

For 7Z, RAR, CAB and TAR archives, compressed or not, click **Load preview**. QuarkFold has to read through the archive first, which can take a while. Older QFold archives without an index have no preview.

### Repack in the app

Open an archive and click **Repack…**. In a narrow window it can be under **More**. Choose `.qfold` or 7Z and click **Check savings**. QuarkFold builds the new archive in temporary storage and tests it. It shows both sizes and what the new archive does not keep. The new one is saved only if you click **Save as new archive…**. The old archive stays as it is. The temporary files are not encrypted. Software packages and comic archives cannot be repacked.

### Solid 7Z

Choose **Add → .7z → Small size**. Files can share an LZMA2 history, which helps when they have similar contents. A group contains up to 32 MiB or 256 entries, whichever comes first. Larger files stream alone. Reading a single file can require decoding earlier files in its group. **Balanced** and **Fast** compress files individually. All three presets support passwords.

### Split and join files

Select one file, click **File tools → Split / Join**, choose a maximum part size in MiB and save to a new folder. Send the numbered parts and `SHA256SUMS` together. To restore, click **File tools → Split / Join → Choose parts folder** and save under a new name. The app verifies each part and the full file before publishing the result.

```sh
quarkfold bench photos --extended --preset small
quarkfold create backup.7z photos --preset small
quarkfold split backup.7z parts --size-mib 100
quarkfold join parts restored.7z
quarkfold test restored.7z
```

The parts are contiguous slices of an existing file. Encrypted archives stay encrypted. The original archive name and sizes are visible. QuarkFold requires its own manifest for joining and supports up to 9,999 parts and 256 GiB by default. Checksums can identify transfer damage. They cannot replace missing data or authenticate the sender.

### Install on Windows

Setup adds a Start menu shortcut and lets you choose classic File Explorer actions. Your default apps stay unchanged. Right-click one or more files and folders and choose **QuarkFold → Create archive**. For **Extract archive** or [**Extract here**](#extract-here), select one or more supported archives. On Windows 11, use **Show more options** or Shift + right-click. For selections too long for a Windows command line, select the items inside QuarkFold and use **Add**.

After installation, right-click an archive and choose **Open with → Choose another app → QuarkFold** to browse it. Choose **Always** if you want double-click to use QuarkFold for that extension. Windows matches the final suffix, so `.tar.gz` shares its menu with `.gz`. Standalone compressed streams are unsupported.

Archives that open with QuarkFold have an icon for their type, such as ZIP, 7Z, RAR or `.qfold`. If you chose QuarkFold for a type in 0.15.1 or earlier, Windows keeps showing the older common icon. Choose QuarkFold once more for that type, as above or in **Settings → Apps → Default apps**.

**Windows 11 installer from 0.11.1** · Setup and in-app updates include the modern menu automatically. The checkbox controls only the classic menu. Close all QuarkFold windows and approve the Windows prompt for the bundled MSIX. If registration fails, Setup stops before replacing the app. Removing QuarkFold also removes the matching managed menu package.

**Windows 11 x64 preview in 0.11.0 and earlier** · The [Explorer MSIX](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Explorer-x64.msix) adds the same actions to the modern menu, sometimes under **App extensions**. It includes its own desktop executable and must be updated or removed separately. This unsigned package is for testing. Verify the download against the release checksums and only install it if you trust the source. From an administrator PowerShell window in the download directory, run `Add-AppxPackage -Path .\QuarkFold-Explorer-x64.msix -AllowUnsigned`. To remove the preview, run `Get-AppxPackage -Name La2o.QuarkFold.ExplorerPreview | Remove-AppxPackage`.

Run Setup again to change the classic menu option. To uninstall, use **Settings → Apps → Installed apps**.

### Check for updates

QuarkFold checks GitHub once at startup without a popup. **Check for updates** in the bottom-right corner repeats the check. When a newer stable release exists, the button changes to **Update to v…**. Downloads start only when you click.

On Windows x64, run Setup once to upgrade from 0.5.0 or earlier. From 0.6.0 onward, the standard per-user installation downloads the next installer directly from GitHub and verifies its size, SHA-256 and [QuarkFold signature](packaging/windows/UPDATES.md). You can cancel the download. Setup waits for this window's jobs and dialogs to finish, updates the existing installation, preserves the classic menu preference and reopens the app. Close other QuarkFold windows and CLI jobs first.

Portable copies, Linux, macOS, the standalone Explorer preview and releases without the required update metadata use the GitHub release page for manual updates.

The request includes the app version. Filenames and archive contents stay on your device. The CLI works offline.

## Command line

```sh
quarkfold create backup.zip photos notes.txt
quarkfold create backup.tar.zst photos --preset fast --threads 4
quarkfold create backup.7z photos --repair-data normal
quarkfold list backup.zip
quarkfold test backup.zip
quarkfold extract backup.zip restored
quarkfold bench photos
quarkfold formats
```

`--repair-data normal` or `strong` also saves a [repair file](#recovery-records) beside the new archive, here `backup.7z.qfr`. It works with `--auto` too. If only the repair file fails, the archive stays and the command ends with an error.

### Names in old archives on the command line

`list`, `test`, `extract`, `edit` and `repack` read [old names](#names-in-old-archives) as the app does. After a guess they say which alphabet was used and which others fit. Choose one with `--names`. They also say if the archive has no old names and the option had no effect.

```sh
quarkfold list old.zip --names Shift_JIS
quarkfold extract old.zip restored --names Shift_JIS
```

`mixed` is for archives that hold names in UTF-8 and in the DOS alphabet. `quarkfold list --help` shows all choices.

### QuarkFold Auto

Auto samples up to 256 KiB and chooses one format for the selection. Give it a base name and it appends the chosen extension.

```sh
quarkfold create --auto backup photos notes.txt --preset balanced
```

<details>
<summary>How the three presets choose a format</summary>

Small selections use ZIP, which can store individual files unchanged. Fast and Balanced also fall back to ZIP when Zstandard saves at most 1% on the sample.

- **Fast** favors LZ4 when its sample is within five percentage points of Zstandard.
- **Balanced** tries Gzip and Brotli, choosing the smaller of the two if it saves at least 12% over Zstandard on the sample.
- **Small** compares Zstandard, Brotli, Gzip, Bzip2 and XZ and picks the smallest sample. It uses ZIP if none saves more than 1%.

Sampling skips archive headers and can miss unusual files. Choose an explicit extension if the recipient needs a particular format. Auto never selects `.qfold`.

</details>

## Password protection

Select a supported format, check **Protect with password**, choose a destination and enter the password twice. When an archive needs a password, the app asks for it. It keeps the password of the open archive in memory until you leave that archive, so testing, extracting, previews and edits do not ask again. Passwords that worked are also tried on the next protected archive. They stay in memory until you close QuarkFold. An edited archive keeps the same password. Some ZIP and 7Z archives show their names without a password. Then QuarkFold asks when it first needs it.

On Windows you can tick **Remember on this PC** when you type a password. It is saved in the Windows Credential Manager once it has worked, and QuarkFold tries it before it asks. **Type a password** stops the search. See and remove what is saved under **Backups → Saved passwords**. Windows protects saved passwords from other accounts, but [programs that you run can read them](SECURITY.md#known-limits).

| Format | Protection | Can someone see the filenames without the password? |
|---|---|---|
| `.zip` | AES-256 for file contents | **Yes.** File and folder names remain visible. |
| `.7z` | AES-256 for contents and the archive header | No |
| `.qfold` | [Binary age encryption](https://age-encryption.org/v1) with scrypt around the entire QFold stream | No |

Encrypted v6 requires **0.5.0 or later**. Encrypted v5 requires **0.2.1 or later**. You can browse and extract selected files after entering the password.

```sh
quarkfold create private.qfold documents --password
quarkfold extract private.qfold selected --select documents/notes.txt --password
quarkfold create private.7z documents --password
quarkfold list private.7z --password
quarkfold test private.7z --password
quarkfold extract private.7z restored-private --password
```

QuarkFold also opens RAR 5 archives with a password, but not RAR 4. RAR can encrypt the contents only or the filenames too.

`--password` opens a hidden interactive prompt. It also works with `edit`, `update`, `repack` and `repair`. Keep the password out of command arguments. QuarkFold cannot recover a lost password. Password protection is unavailable with Auto, **Compare formats** and `bench`.

## Links and permissions

The desktop and CLI stop at a link or junction by default and show the path. Choose **Skip and report** or pass `--links skip` to omit links during creation, or during extraction of ZIP, 7Z, RAR and TAR. The desktop lists an archive first. If the listing stops at a link, it offers **Extract and skip links**. The app offers the same choice when you extract several archives. Check the list of skipped paths before relying on the archive. A link to a directory can represent an entire missing tree. Device files, pipes, sockets and other special entries remain unsupported, and so do file copies in RAR. QuarkFold refuses ZIP archives with several files of the same name. Testing or extracting any archive stops if one name stands for a file and a folder at once. QuarkFold refuses TAR archives with sparse files and names the first one. It skips the global headers that `git archive` writes.

```sh
quarkfold create project.qfold project --links skip
quarkfold create project.tar.zst project --links preserve
quarkfold extract project.tar.zst restored --links preserve
```

**Preserve** works with TAR and compressed TAR only. Opt in separately at creation and extraction. A relative symbolic link must point to a regular file included in the same archive. Absolute paths, parent references, links to directories, links to links and junctions cannot be preserved. Windows may require permission to create symbolic links.

On Unix, ZIP and TAR extraction retain ordinary file permissions where available, including execute bits. QuarkFold strips special bits and group and other write access. Restored directories retain owner access. Directory modification times are applied after children where supported. A date that an archive format or the target drive cannot hold becomes the nearest possible one. ZIP, for example, begins in 1980. QFold v6 keeps its existing metadata layout. An edit of a ZIP keeps the Unix permissions of its entries, also on Windows, except for the special bits. It keeps the comment of the archive but loses those of its entries. An edit of a 7Z does not keep Unix permissions. Do not rely on a round trip for ownership, ACLs, arbitrary streams or all timestamps.

On Windows, file extraction from an archive marked Internet or Restricted writes that zone to the extracted files before publishing the destination. QuarkFold omits source URLs. Choose an NTFS destination if the required mark cannot be saved. This applies to ordinary archive extraction, including selected QFold files. `repack` and changes to an archive itself keep the mark of the old one. Edited copies, joining split parts and streaming bytes are outside this guarantee.

Use a new destination. The default limits are one million entries and 256 GiB of uncompressed data. Some parser allocations and processing times remain unbounded. Use trusted inputs and independently verify important backups. Integrity checks vary by format.

## Formats

QuarkFold writes 13 formats. CAB files, software packages and comic archives can be opened, tested and extracted.

| Extension | Method | Operations |
|---|---|---|
| .qfold | QuarkFold v1 through v6 | Create v6, list, test and extract supported versions |
| .zip | Deflate or Store, chosen per file | Create, list, test, extract |
| .7z | LZMA2, optional solid groups | Create, list, test, extract |
| .tar.zst | Zstandard | Create, list, test, extract |
| .tar.lz4 | LZ4 | Create, list, test, extract |
| .tar.gz | Gzip | Create, list, test, extract |
| .tar.br | Brotli | Create, list, test, extract |
| .tar.bz2 | Bzip2 | Create, list, test, extract |
| .tar.xz | XZ | Create, list, test, extract |
| .tar.lzma | LZMA | Create, list, test, extract |
| .tar.lz | Lzip | Create, list, test, extract |
| .tar.sz | Framed Snappy | Create, list, test, extract |
| .tar | Uncompressed | Create, list, test, extract |
| .rar | RAR 5, and [most of RAR 4](#rar-archives), via [a changed rar-reader](vendor/rar-reader/README.md) | List, test, extract |
| .cab | Single-volume Microsoft Cabinet with ASCII or UTF-8 names, via [ms-cabinet](https://crates.io/crates/ms-cabinet) | List, test, extract |
| .jar, .war, .ear, .apk, .aab, .epub, .whl, .nupkg, .vsix, .xpi, .kmz, .cbz | ZIP contents | List, test, extract |
| .cbr, .cb7, .cbt | RAR, 7Z and TAR comics respectively | List, test, extract |

### RAR archives

Several parts (`.part1.rar`, or `.rar` with `.r00`) are read as one archive. Keep them in one folder and open the first. Dates of files and folders are restored. RAR 5 stores them in UTC. RAR 4 stores local time without its zone, so QuarkFold assumes yours, as other programs do.

These RAR archives are refused:

- RAR 4 with a password
- RAR 4 solid archives, except for their first file
- Compression from before RAR 2.9, or the new kind of RAR 7 for dictionaries that are not a power of two or above 4 GiB
- Dictionaries above 512 MiB, if the files need them
- Links, unless you skip them, and file copies

Detection uses the extension. TAR shortcuts include `.tgz`, `.txz`, `.tbz2`, `.tbz`, `.tzst`, `.tar.zstd`, `.tlz4` and `.tlz` (LZMA). Fast, Balanced and Small apply to QFold, ZIP, Zstandard, Gzip, Brotli, Bzip2, XZ, LZMA, Lzip and 7Z.

Package support covers the files inside each container, subject to its reader's limits. QuarkFold does not install apps, validate package signatures or unlock protected books.

## Zarr for scientific data

The [Python plugin](zarr/README.md) compresses Zarr chunks independently. Read one tile of a satellite image without unpacking the rest. It supports Zarr storage formats 2 and 3 through Zarr-Python 3. Each reader needs the plugin installed.

In a source build, [convert an existing local array](zarr/README.md#convert-an-existing-local-array) with `python -m quarkfold_zarr convert input.zarr output.zarr`. The converter checks the metadata and compares each restored chunk with its source before publishing a new store.

On one [8 MiB Sentinel-2B crop](zarr/SENTINEL.md) used in development, QFold Fast made the smallest lossless uint16 chunks. Zstd 1 was fastest to write and read. Blosc Zstd 3 with bitshuffle produced the smallest lossless output when we converted the same pixels to float32. The [raw results](zarr/results/) include memory measurements and a separate lossy BitRound experiment.

## QuarkFold archives

[Why QFold v5 can recover the original bytes](QFOLD-PROOF.md) explains the matching assumption, proves the block transforms are reversible and derives the exact archive size formula.

QuarkFold defaults to [QFold v6 Balanced](QFOLD-V6.md). Keep a separate backup of important files. Choose **Add → .qfold** to use QFold. It compresses independent blocks in parallel. It can predict numbers in logs and CSV files, separate correlated binary fields before Zstandard compression or store bytes unchanged. Each block keeps the smallest representation tried.

| Archive version | Format history and current support | Reader |
|---|---|---|
| v1 | Early archives, including `.qf` files with a recognized header | 0.1.0 or later |
| v2 | Legacy mode without matching references | 0.1.0 or later |
| v3 | At least one whole-file reference, no partial references | 0.1.0 or later |
| v4 | At least one reference to a matching section | 0.2.0 |
| v5 | Read existing indexed archives | 0.2.0 or later |
| v6 | New archives, edited copies and **Compare formats** | 0.5.0 or later |

These reader versions apply to unencrypted archives. [Read the format specification and version history](QFOLD.md#format-history-and-compatibility).

### Indexed QFold

Choose **Add → .qfold**. The writer matches small duplicates as it reads them, checks larger files for shared sections and stores a compressed directory. This helps when several versions of a project share data. On unrelated files, the extra scan and index may cost more than they save.

Open a v5 or v6 archive, select entries and click **Extract selected**. Selecting a folder includes its descendants. Press Escape outside the search field to clear the selection and use **Extract all**. Listing checks the directory. Selected extraction checks the blocks it needs. Use **Test** for a full integrity check.

```sh
quarkfold create backup.qfold projects
quarkfold list backup.qfold
quarkfold extract backup.qfold restored --select projects/notes.txt --select projects/photos
quarkfold test backup.qfold
quarkfold bench projects --extended
```

### Add, remove or rename entries

```sh
quarkfold edit backup.qfold larger.qfold --add new-project
quarkfold edit backup.qfold smaller.qfold --remove projects/old
quarkfold edit backup.qfold renamed.qfold --rename projects/notes.txt projects/ideas.txt
```

The original stays unchanged. For a v6 archive QuarkFold [copies the compressed blocks that stay the same](QFOLD-V6.md#edits-that-copy-compressed-blocks), keeps the archive's compression and compresses only what is new. An added file that equals one in the archive usually takes little space. The search for it reads at most 64 MiB of the archive's content, or twice the size of the added files if that is more, so it can miss one of many files with the same size and store it in full. A file that only resembles one in the archive is always stored in full. Add `--preset` to compress everything again instead, for example after many small additions.

To replace a file or folder at the archive root, use `--remove` and `--add` with the same name in one command. There is also `--add-as PATH NAME`, which adds a file or folder under an exact archive path.

With `--in-place` instead of a second archive, QuarkFold changes the archive itself. The new archive is complete and verified before it takes the name. The previous one stays beside it, for example as `backup - before edit.qfold`, until you delete it. If a `.qfr` file belongs to the archive, it is made again and the previous one stays as `backup - before edit.qfold.qfr`. If the archive changes in the meantime or another program keeps it open, nothing is replaced. After a crash or power loss, a folder named `quarkfold-edit-` and some letters can stay beside the archive. Delete it when no edit is running.

On Windows the new archive gets the access rights of a new file in its folder. An archive with other rights is refused, because more people could read the new one. This includes archives that were moved here from a folder with other rights. To edit such an archive in place, set the rights for the folder and let the archive inherit them. On Linux and macOS it keeps its permissions and its group. If the group cannot be kept, it gets no rights. Linux access lists are kept as well, those of macOS are not.

With `--password` the new archive gets the same password. An edit of a protected v6 archive writes no unpacked files to temporary storage. Edits with `--preset` and edits of ZIP, 7Z and earlier QFold versions unpack all files to temporary storage without encryption and rebuild the archive. So do a few very large v6 archives. The command says so when it has done this.

### Update a backup

```sh
quarkfold update backup.qfold projects --dry-run
quarkfold update backup.qfold projects
```

`quarkfold update` compares a v6 archive with the folder it was made from and stores only what is new or changed. The previous archive stays beside the new one, as with `--in-place`. Files that are gone from the folder stay in the archive unless you add `--delete`. One exception: if a file now has the name of a deleted folder, the files of that folder leave the archive.

Files of the same size and date count as unchanged. Dates are compared in whole seconds. Add `--exact` to compare the content of these files as well. A changed file is stored in full.

The folder stands for the only folder at the top of the archive, also under another name. If the archive has several entries at the top, choose the folder that holds all of them. What else is in that folder is listed as not in the archive and left out. Add it once with `edit --add` to include it in later updates. A missing or empty folder is an error and never counts as deleted files. If a file or folder has become a link, `--links skip` keeps what the archive has in its place. A new date of a folder alone is no reason for an update, but it is stored with the next one.

### Convert an archive

```sh
quarkfold repack old.zip new.qfold
quarkfold repack old.rar new.7z --preset small
```

`repack` unpacks any archive that QuarkFold can read to temporary storage, builds and tests a new one and prints both sizes. The old archive stays unchanged. Names, folders, dates and Unix permissions carry over as far as the new format has a place for them. The command lists what it does not keep, for example comments, owners or, in a `.qfold`, Unix permissions. Comments and extra data in a RAR cannot be detected. With `--password` the new archive gets the same password, but the temporary files are not encrypted. Software packages and comic archives are refused.

### QFold matching options

**Adaptive** checks samples before scanning files for shared sections. This can miss isolated repeats. **Thorough** scans every eligible file for repeats. Use Thorough for edited backups when matching is more important than creation speed.

```sh
quarkfold create backup.qfold projects --thorough --memory-mib 128
quarkfold bench projects --thorough
quarkfold extract backup.qfold restored --memory-mib 128
```

**Worker memory** is a session setting in the creation dialog. The CLI accepts a target of 64–65,536 MiB. It reduces worker counts and, for QFold, matching table sizes. It also applies to creating ZIP and TAR.GZ. Directory metadata, codec allocations and other buffers can raise total RAM above the target. Compare results can be sorted by size, creation time or test time. **Copy results** copies tab-separated measurements without paths.

[QFold v6](QFOLD-V6.md#indexed-hybrid) adds a rolling window for recent data and a **Small** preset that tries LZMA and PPMd. Small can take substantially longer to create and restore. The new reader also opens indexed `.q6lab` previews. [View earlier comparisons](benchmarks/hybrid/README.md).

### Recovery records

Recovery records are the repair data in a `.qfr` file. The app can [save them with a new archive](#add-repair-data-to-an-archive). For an archive that you already have, select it while it is healthy and choose **File tools → Recovery → Create recovery records…**. Keep the `.qfr` file private. To repair a file whose `.qfr` is somewhere else, choose **Repair a copy…** there and supply the damaged file, the matching records and a new output path.

```sh
quarkfold recovery backup.qfold backup.qfold.qfr
quarkfold repair --check damaged.qfold backup.qfold.qfr
quarkfold repair damaged.qfold backup.qfold.qfr repaired.qfold
quarkfold test repaired.qfold
```

The records divide the archive into pieces of 4 to 32 KiB. They restore lost pieces from one long stretch, a missing end or separate bad spots. Unreadable sectors count as lost pieces.

| Amount | Size | Repairs |
| --- | --- | --- |
| `--amount normal` (default) | 3 to 4%, at least 21 KB | Up to 2.5% of the archive in one stretch |
| `--amount strong` | 10 to 11%, at least 37 KB | Up to 9% of the archive in one stretch |

A single bad byte costs a whole piece, so many separate spots use up the records sooner than one stretch. Archives above 512 MiB are divided into several groups. A full group can lose 512 pieces, or 1,664 with `strong`, and one group with more than that makes the archive irreparable. The smallest size makes records take a larger share of an archive below 512 KiB. Damage in the records themselves uses up part of what they can repair. Inserted or removed bytes in the middle of an archive cannot be repaired, because everything after them moves.

`repair --check` only reads. It says that the archive is not damaged, can be repaired, has too much damage, or belongs to another version. If an archive passes its own test but its index has changed, it was edited after the records were made, and `repair` refuses to bring the earlier version back. A protected archive needs `--password` for this test.

An edited archive can also be damaged. QuarkFold is sure that only damage is repaired if a ZIP, 7Z or QFold archive fails its test but still has its length and its original index. In all other cases it warns that it cannot tell, and the repaired copy may be an earlier version. This includes a missing end, a damaged index, compressed TAR files and file types that QuarkFold does not know. If nothing is damaged, no copy is written.

Older `.qfr` files still repair one unknown 1 MiB chunk in each 64 MiB. Create new records to get the stronger protection. QuarkFold 0.15.1 and earlier cannot read them. Records of an unprotected archive reveal stored bytes. They cannot authenticate an untrusted source. Keep independent backups.

### Find matching sections

QFold v6 automatically looks for identical files and shared sections. To scan all eligible files, select **Thorough** in the desktop app or use the CLI.

```sh
quarkfold create revisions.qfold project-one project-two --thorough
quarkfold test revisions.qfold
quarkfold extract revisions.qfold restored-revisions
```

Scripts that used `--v5`, `--indexed` or `--legacy` should remove those switches. Replace `--deduplicate` with ordinary creation and `--deep-deduplicate` with `--thorough`. The app rejects retired flags to avoid silently writing a different format than requested.

## Development

Use stable Rust and a C compiler for the bundled Zstandard codec. Windows builds need Visual Studio's C++ build tools and the Windows SDK. The [CI workflow](.github/workflows/ci.yml) lists Linux build dependencies.

```sh
cargo build --release --workspace --locked
cargo run --release -p quarkfold-desktop
cargo run --release -p quarkfold -- formats
```

Binaries land in `target/release`. To build the Windows x64 installer, run `./packaging/windows/build.ps1` in PowerShell. It uses an existing NSIS compiler or downloads and checks a portable copy.

Development installers are unsigned by default. For a signed Windows build, pass the thumbprint of a trusted code-signing certificate from the current user's Personal store to [the packager](packaging/windows/build.ps1).

```powershell
./packaging/windows/build.ps1 -SigningThumbprint $thumbprint
```

This option uses [Windows SDK SignTool](https://learn.microsoft.com/en-us/windows/desktop/seccrypto/signtool) with SHA-256 and a timestamp service. It signs and checks both executables, the Explorer DLL and the final setup EXE. A signing or verification error stops the build. The separate Explorer preview MSIX retains its existing identity and packaging path. The [Windows updater](packaging/windows/UPDATES.md) uses its own detached release signature.

<details>
<summary>Workspace, performance notes and test commands</summary>

The [engine](crates/engine) handles codecs and file operations for the [CLI](crates/cli) and the [egui desktop app](crates/app). ZIP and Gzip use the encoder in [qf-deflate](vendor/qf-deflate). Files over 2 MiB and the TAR stream are cut into pieces of 2 MiB, and all threads work on them. At most two pieces per thread wait. The archive has the same bytes for any number of threads. A memory target reduces the threads, not the pieces. Streaming Zstandard can use multiple workers at 8 MiB or larger.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --release --locked
```

</details>
