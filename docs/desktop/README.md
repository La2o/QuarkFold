# Creating and managing archives

[Download QuarkFold](../../README.md#downloads) · [Windows integration](../../packaging/windows/README.md) · [Format guide](../../README.md#formats) · [Command line](../../README.md#command-line)

## Navigate QuarkFold

- Use the globe beside the theme button to switch between English, Arabic, Spanish, French and German. The selection is saved on this device. [Translation coverage and contributions](../../crates/app/locales/README.md)
- Click an ancestor folder in the path to go there. Click the final name or the copy icon to copy the full path.
- Click **Name**, **Type** or **Size** to sort. Click the same heading to reverse the order. Folders stay first and selections follow the original entries. The × in the filter clears it.

### Browse folders in place

In the development build, click the arrow beside a folder to expand or collapse it. Click a name to select it. Double-click a local folder to enter it. Inside an archive, double-click a folder to toggle its contents. ZIP folders inferred from file paths only group items for browsing.

Sorting keeps children under their folder. Search shows full paths across the archive or the folders already loaded from disk. Clear the filter to return to your tree. Collapsing a branch clears hidden selections. When adding both a folder and a file inside it, QuarkFold includes the folder once.

![Expanded archive with nested folders and a selected PDF](tree-dark.png)

[Light theme](tree-light.png) · Development preview using example names and sizes

## Make your first archive

1. Select files or folders in the main QuarkFold window, then click **Add**. Hold **Ctrl** while clicking to select several folders. You can also drag a folder into QuarkFold.
2. Choose **QFold v6 Balanced** for a backup you will open in QuarkFold. Choose **ZIP** if you need to share it with someone using a standard file manager.
3. Click **Estimate** for a preview, or go straight to **Choose destination…**. Save under a new name outside the input folder.
4. Open the finished archive and click **Test**. A successful test shows the archive name, entry count, bytes checked and elapsed time. Press **Enter** or click **OK** to dismiss it.

For important data, extract a copy to a new folder and check it against the originals before removing anything. A successful archive test checks the data and integrity information available inside the archive. It cannot tell you whether you included every file you intended to back up.

### Choose folders after pressing Add

**Ctrl-click** a selected item to deselect it (⌘-click on macOS). In 0.11.1, **Clear selection** in the status bar or **Esc** clears every selected row. Press **Add** with no rows selected to start a new selection.

In the picker, check files or folders, then click **Open** to include them. Double-click a folder to see its contents. Changing locations clears the current selection.

In 0.11.1, clicking the folder icon also selects the folder. **Use this folder** includes the current folder when no rows are selected. **Browse** switches to Home or a drive. **Select folders…** opens the system folder chooser. Confirming there adds the folders alongside any checked items and takes you directly to **Create archive**. In 0.11.0, the system chooser under **Browse** changes location, so use the checkboxes in QuarkFold instead.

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

![Choose XZ level 9 in the development build](xz-level.png)

## Estimate, analyze or compare?

| If you want to… | Choose | What happens |
| --- | --- | --- |
| Preview the time and size for one format | **Add → Estimate** | QuarkFold scans the selection and compresses up to 2 MiB of samples in memory. |
| Get a format recommendation | **Add → QuarkFold Auto → Analyze files** | A sample comparison recommends a format for the selected preset and explains why. |
| Measure actual sizes | **Benchmark** or **Add → Compare formats** | QuarkFold creates and tests archives in seven formats, or ten with the extra formats enabled. You can save the smallest copy or ZIP. |

**Estimate** can show a range when different parts of the sample compress differently. The range is a projection. The final result can fall outside it, especially with repeated files, mixed media or lots of small files. Time excludes queue wait, encryption and writes to the destination drive.

**Compare formats** takes longer and uses temporary disk space. It creates unencrypted copies, so it is unavailable while password protection is selected. See [how comparison works](../../README.md#compare-once-save-your-choice).

Compare **Create MiB/s** and **Test MiB/s** to see how quickly QuarkFold processes the original data. Testing checks the archive without writing a restored folder. **Saved MiB/s** measures the space saved for each second spent on creation. Read elapsed time in **Create ms** and **Test ms** or use **Copy results** for a spreadsheet.

## Folders with links

**Stop and show path** identifies a link or junction that would interrupt creation. Select **Skip and report** to omit linked items. Review **Skipped links** and use **Copy list** to keep a record. Check that the missing paths are backed up elsewhere.

With TAR or compressed TAR you can choose **Preserve** for relative symbolic links to included files. Choose it again when extracting a trusted archive. ZIP and TAR also offer skipping during extraction. See [link restrictions and permission handling](../../GUIDE.md#links-and-permissions).

## Run several jobs

Start creating the first archive, click **Background**, then use **Add** again. Choose **Add to queue…** for the next archive. Click **Jobs** at the bottom of the window to open the dashboard.

| Control | Effect |
| --- | --- |
| **Pause** / **Resume** | Stop the current job at its next processing boundary or continue it. A block already being encoded may finish first. |
| **Hold next jobs** / **Resume queue** | Let the active job finish and hold the waiting list, or allow the next job to start. |
| **Details** | See the current file, bytes processed and compression ratio when available. |
| **Remove** | Take a waiting job out of the queue. The source files stay on disk. |
| **Retry** | Queue another attempt after a failure or cancellation during creation. Restore any missing input first. The destination must be free. |
| **Show file** | Locate a completed archive. |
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

## Restore selected files

Open an archive, select the entries you want and click **Extract selected**. With no selection, **Extract all** restores the whole archive. Choose a new folder for the output. Indexed QFold archives can skip unrelated frames. Use **Test** when you want to check the entire archive.
