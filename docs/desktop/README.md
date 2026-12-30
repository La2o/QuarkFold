# Creating and managing archives

[Download QuarkFold](../../README.md#downloads) · [Windows integration](../../packaging/windows/README.md) · [Format guide](../../README.md#formats) · [Command line](../../README.md#command-line)

## Navigate QuarkFold

- Use the globe beside the theme button to switch between English, Arabic, Spanish, French and German. The selection is saved on this device. [Translation coverage and contributions](../../crates/app/locales/README.md)
- Arabic places the navigation sidebar and the start of each row on the right. Filenames and paths keep their original order. See the [light](rtl-light.png) and [dark](rtl-dark.png) layouts at the minimum window size.
- Click an ancestor folder in the path to go there. Click the final name or the copy icon to copy the full path.
- Click **Name**, **Type** or **Size** to sort. Click the same heading to reverse the order. Folders stay first and selections follow the original entries. The × in the filter clears it.

### Browse folders in place

Click the arrow beside a folder to expand or collapse it. Click a name to select it. Double-click a local folder to enter it. Inside an archive, double-click a folder to toggle its contents. ZIP folders inferred from file paths only group items for browsing.

Sorting keeps children under their folder. Search shows full paths across the archive or the folders already loaded from disk. Clear the filter to return to your tree. Collapsing a branch clears hidden selections. When adding both a folder and a file inside it, QuarkFold includes the folder once.

![Expanded archive with nested folders and a selected PDF](tree-dark.png)

[Light theme](tree-light.png) · Development preview using example names and sizes

### Open a local document

Double-click a PDF or another [supported document or image](#open-a-file-inside-an-archive) in the folder browser to open the **original file** with your system's default app. This works in an expanded folder and in search results. Saving changes in the viewer can change the original. On Windows, QuarkFold follows your double-click speed setting.

### Open a file inside an archive

Double-click one of these files:

- Documents: PDF, Word (.docx), Excel (.xlsx) and PowerPoint (.pptx)
- Text: .txt, .csv, .tsv, .md, .log, .json and .srt
- Pictures: PNG, JPEG, GIF, WebP, BMP, TIFF, HEIC and AVIF
- Sound: MP3, M4A, WAV, FLAC, Ogg and Opus
- Video: MP4, MOV, MKV, WebM and AVI

Programs, scripts, web pages, shortcuts, playlists and documents with macros do not open this way. The message for them has a button that extracts the file, or the whole archive if the format cannot extract single files.

QuarkFold checks a single file and opens a temporary copy with the default app for that extension. Change the association in your operating system's default app settings. For downloaded or protected archives, confirm that you trust the file before opening it.

Use **Save As** in the viewer to keep edits. Changes to the temporary copy do not update the archive. The temporary file is unencrypted even if the archive has a password. QuarkFold tries to remove it on startup once it is 24 hours old and retries locked files on later startups. The copy keeps the Windows download warning mark.

ZIP and indexed QFold can go directly to a file, and so can RAR unless the archive is solid. TAR and its compressed variants, 7z and CAB may need to read the entire archive. Only the selected file is saved. For older unindexed QFold archives, other file types or files larger than 64 MiB, extract first. Only open documents from sources you trust.

### Work inside an open archive

You can change an archive while it is open. The [user guide](../../GUIDE.md#change-files-inside-an-archive) describes each step.

- [Add, rename and delete files](../../GUIDE.md#change-files-inside-an-archive) in `.qfold`, ZIP and 7Z archives, with **Undo**.
- [Update a backup](../../GUIDE.md#update-a-backup-in-the-app) from its folder.
- [Preview pictures and text](../../GUIDE.md#preview-pictures-and-text) without extracting them.
- [Repack](../../GUIDE.md#repack-in-the-app) and see how much space it saves before you keep the result.
- Type the [password of a protected archive](../../GUIDE.md#password-protection) once.

### Make and unpack archives with fewer clicks

- [Extract here](../../GUIDE.md#extract-here) puts the files next to the archive with one click, also from Explorer.
- [Extract several archives](../../GUIDE.md#extract-several-archives) at once, each into its own folder.
- [Move the archive to the Recycle Bin afterwards](../../GUIDE.md#move-the-archive-to-the-recycle-bin-afterwards), if everything was extracted.
- [Read the names of old archives](../../GUIDE.md#names-in-old-archives) in the right alphabet.
- [Create a separate archive for each item](../../GUIDE.md#a-separate-archive-for-each-item) that you selected.
- [Add repair data](../../GUIDE.md#add-repair-data-to-an-archive) that can mend an archive if parts of it go bad.

### Use the keyboard and mouse buttons

| Press | To |
| --- | --- |
| **Alt+Left**, **Alt+Right** or the side buttons of the mouse | Go to the previous or next folder or archive |
| **Up**, **Down**, **Home**, **End**, **Page Up**, **Page Down** | Move through the list. Hold **Shift** to select more |
| **Right**, **Left** | Open or close a folder in the list. Arabic swaps them |
| **Enter** | Do what a double-click does |
| **Backspace** | Go one folder up |
| **Ctrl+F** | Filter by name |

Going back to an archive reads it again.

## Make your first archive

1. Select files or folders in the main QuarkFold window, then click **Add**. Hold **Ctrl** while clicking to select several folders. You can also drag a folder into QuarkFold.
2. Choose **QFold v6 Balanced** for a backup you will open in QuarkFold. Choose **ZIP** if you need to share it with someone using a standard file manager.
3. Click **Estimate** for a preview, or go straight to **Choose destination…**. Save under a new name outside the input folder.
4. In **Archive created**, check the final size, space saved and creation time alongside any estimate. **Open folder** takes you to the file. **Not verified** means the archive still needs a check. Click **Test archive** to run one.

For important data, extract a copy to a new folder and check it against the originals before removing anything. A successful archive test checks the data and integrity information available inside the archive. It cannot tell you whether you included every file you intended to back up.

### Choose folders after pressing Add

**Ctrl-click** a selected item to deselect it (⌘-click on macOS). In the main window, **Clear selection** or **Esc** clears every selected row. Press **Add** with no rows selected to start a new selection.

1. Check files or folders. Double-click a folder to look inside, or use **Browse** to switch drives. In 0.14.0, the selection stays on the right as you move between folders.
2. Click **×** to remove one item or **Clear selection** to start over. Selecting a folder includes its contents once, even if you already checked a file inside it.
3. Click **Open** to continue. In **Create archive**, click **Edit selection…** to go back and adjust the list.

With nothing checked, **Use this folder** includes the current folder. **Select folders…** opens the system folder chooser. Confirming there adds those folders to your selection and takes you directly to **Create archive**.

## Choose a compression level

Choose a preset or drag **Level** to a whole number. Lower levels usually finish sooner. Higher levels may save space and use much more memory. For example, choose **.tar.xz** and drag to **9** for the highest regular XZ preset. This does not enable XZ Extreme.

| Format | Available levels |
| --- | --- |
| ZIP, gzip, bzip2 | 1–9 |
| 7z, XZ, LZMA, Lzip | 0–9 |
| Brotli | 0–11 |
| Zstandard | 1–22 |

**Estimate** uses the selected level. **Compare formats** uses its own presets. Click **Reset** for the format default or select any preset to return to automatic settings. Changing formats also resets the slider.

A manual ZIP level turns off automatic adjustment for large files. With 7z, starting from **Small size** keeps files grouped when you move the slider. Start from **Fast** or **Balanced** for independent files. QFold chooses an encoding for each block, so it uses presets. TAR, LZ4 and Snappy have no slider.

![Choose XZ level 9](xz-level.png)

## Estimate, analyze or compare?

| If you want to… | Choose | What happens |
| --- | --- | --- |
| See what takes up space | **Add → Space breakdown** | See the largest folders and files, estimates by file type and identical copies. QuarkFold compares duplicate candidates byte for byte. It leaves your files untouched. |
| Preview the time and size for one format | **Add → Estimate** | QuarkFold scans the selection and compresses up to 2 MiB of samples in memory. |
| Pick a preset for one format | **Add → Compare presets** | Compare **Fast**, **Balanced** and **Small size** on the same sample. Click **Choose** to apply a preset. |
| Get a format recommendation | **Add → QuarkFold Auto → Analyze files** | A sample comparison recommends a format for the selected preset and explains why. |
| Measure actual sizes | **Benchmark** or **Add → Compare formats** | QuarkFold creates and tests archives in seven formats, or ten with the extra formats enabled. You can save the smallest copy or ZIP. |

![Compare estimates for the same Canterbury files on Fast, Balanced and Small](presets-dark.png)

[Light theme](presets-light.png) · [Space breakdown in light](space-light.png) or [dark](space-dark.png) · Desktop preview, estimated times only

**Space breakdown** skips links and flags incomplete results when it hits a scan limit or cannot read files. Checking large duplicates can take time. Close the window to stop the scan.

**Estimate** and **Compare presets** give approximate sizes and times. Results can fall outside the ranges, especially with repeated files, mixed media or lots of small files. Time excludes queue wait, encryption and writes to the destination drive. **Working memory** covers compression workers only. QFold shows an estimate in MiB. Other adjustable formats show low, moderate or high use.

**Compare formats** takes longer and uses temporary disk space. It creates unencrypted copies, so it is unavailable while password protection is selected. See [how comparison works](../../README.md#compare-once-save-your-choice).

Compare **Create MiB/s** and **Test MiB/s** to see how quickly QuarkFold processes the original data. Testing checks the archive without writing a restored folder. **Saved MiB/s** measures the space saved for each second spent on creation. Read elapsed time in **Create ms** and **Test ms** or use **Copy results** for a spreadsheet.

## Folders with links

**Stop and show path** identifies a link or junction that would interrupt creation. Select **Skip and report** to omit linked items. Review **Skipped links** and use **Copy list** to keep a record. Check that the missing paths are backed up elsewhere.

With TAR or compressed TAR you can choose **Preserve** for relative symbolic links to included files. Choose it again when extracting a trusted archive. ZIP, 7Z, RAR and TAR also offer skipping during extraction. See [link restrictions and permission handling](../../GUIDE.md#links-and-permissions).

## Save a recurring backup

In **Create archive**, choose the settings, click **Save job…** and give the job a unique name. Uncheck any top-level files or folders you want to leave out of the saved job. QuarkFold keeps the paths and settings on this device. It does not store the password, destination or checkpoint folder.

Next time, open **Backups → Saved jobs** in the sidebar and click **Review**. Check the inputs, choose a destination and enter a password if needed. The job starts only when you tell it to. Removing a saved job leaves the files and archives in place.

## Run several jobs

Start creating the first archive, click **Background**, then use **Add** again. Choose **Add to queue…** for the next archive. Click **Jobs** at the bottom of the window to open the dashboard.

| Control | Effect |
| --- | --- |
| **Pause** / **Resume** | Stop the current job at its next processing boundary or continue it. A block already being encoded may finish first. |
| **Hold next jobs** / **Resume queue** | Let the active job finish and hold the waiting list, or allow the next job to start. |
| **Details** | See the current file, bytes processed and compression ratio when available. |
| **Compact view** | Keep the file, speed and phase ETA in a small floating window. You can pause or resume here. Closing the window leaves the job in its current state. |
| **Remove** | Take a waiting job out of the queue. The source files stay on disk. |
| **Retry** | Queue another attempt after a failure or cancellation during creation. Restore any missing input first. The destination must be free. |
| **Show file** | Locate a completed archive. |
| **Summary** | Review the size, speed and verification status of a completed background job. The summary opens only on request. |
| **Clear history** | Clear recent entries and their retry settings. Completed archives stay on disk. |

Jobs run one at a time. Each job remembers its settings and reads the files as they exist when it starts. A protected job asks for its password at that point, including on retry. Closing QuarkFold ends the session and discards the queue.

### Reading progress

- **Phase ETA** uses recent speed for the current step. A dash or **Estimating…** is normal while scanning, paused or collecting samples. Finishing compression and checking the sources can take additional time after the input reaches 100%.
- **Compression ratio** is the archive size divided by the input size. A 1 GiB input packed into 256 MiB has a 25% ratio and saves 75%. Buffered writes can change the live ratio.
- **Elapsed** excludes time spent paused.

## Restart a large backup

For an unprotected v6 archive, choose **Keep checkpoints…** before starting. Select a private folder outside the inputs. If interrupted, repeat creation with the same settings, sources and checkpoint location. QuarkFold checks the current input bytes before reusing a frame.

> [!WARNING]
> Checkpoints contain unencrypted data and remain after success. Remove the dedicated `QuarkFold-checkpoints` folder when you no longer need it. Password-protected jobs cannot use checkpoints.

## Compare two backups

In the sidebar, open **Backups → Compare backups**. Choose the earlier and later archives, then click **Compare** to see entries added, removed or changed. Use **Swap** to reverse the comparison.

QuarkFold reads the listings without extracting files. It compares paths, file or folder type and size. **Unverified** files can have different contents even when their sizes match. Both listings must be readable without a password.

## Restore selected files

1. Open an archive, select the entries you want and click **Extract selected**. This works for every archive type that QuarkFold opens, except `.qfold` files older than v5. With no selection, **Extract all** restores the whole archive.
2. Choose a new folder. In **Restore preview**, check the entries, destination and required space. If **Available** says **Unknown**, check free space on the drive yourself. Use **Change folder…** if the folder already exists or the drive lacks space.
3. Confirm **Extract selected** or **Extract all**. Cancelling the preview leaves the destination untouched.

If a ZIP, 7Z, RAR or TAR listing fails with **Skip and report** enabled, check the error before choosing **Extract and skip links**. This proceeds without a listing and still validates paths while extracting. Reopen any archive that changed after you selected it.

Open a password-protected archive in QuarkFold first to preview its protected files. Indexed QFold archives can skip unrelated frames. Use **Test** when you want to check the entire archive.
