# QFold v6 research lab

[Verified measurements on Windows, Linux and macOS](benchmarks/3b886d9/PAIRED.md#windows-v6-lab) · [Findings](benchmarks/3b886d9/RESULTS.md#v6-lab)

This opt-in Rust example evaluates codec ideas for a future archive format. **Use the current QuarkFold release for backups.** The lab encodes a single byte stream with its own `Q6LAB` signature. The desktop app, ordinary CLI, Zarr plugin and published `.qfold` readers do not use this framing. Expect it to change or disappear. A lab stream has no file index, random access, encryption or recovery records.

## Run a controlled trial

From the repository root, use Rust and Python 3.12. [Prepare the corpus folders](BENCHMARKS.md#reproduce) or substitute paths to local regular files and directories. Run the following commands in PowerShell.

```powershell
cargo test --locked --release -p quarkfold-engine --example v6_lab
cargo build --locked --release -p quarkfold-engine --example v6_lab
$lab = 'target/release/examples/v6_lab.exe'
python scripts/v6_lab.py $lab artifacts/canterbury artifacts/silesia --runs 3 --threads 8 --memory-mib 256 --work artifacts > artifacts/v6.csv
```

On Linux and macOS the example executable is `target/release/examples/v6_lab`. Use distinct input names. Provide enough free space for the source TAR, the lab stream and the restored TAR. The input TAR must fit within 16 GiB and use paths representable by USTAR. Use only regular files and directories.

The [driver](scripts/v6_lab.py) sorts the inputs and stages one USTAR per dataset. It includes the root name and fixes permissions, owners and timestamps. Both encoders see the same bytes, with the same level, thread settings, framing and integrity checks. The control uses independent 1 MiB Zstandard level 3 blocks and stores blocks that would expand. The adaptive run uses the strategies below. These are **lab-to-lab** results. A direct comparison with indexed v5, a complete archiver or a standalone Zstandard stream would conflate these codec changes with layout and I/O differences.

The driver checks one warmup and alternates measured order. Each timed operation includes launching a fresh process, reading and writing files, framing and checksums. Creating the TAR, hashing it and comparing the restored TAR byte for byte are outside the timers. CSV rows include the TAR's SHA-256, method order, elapsed times, packed bytes, winning block counts and, on 64-bit Windows, peak process working sets. Inspect all samples before comparing medians. Adaptive encoding does extra work and can be slower or produce a larger stream.

## What changes in adaptive mode

1. **Block boundaries.** Streaming FastCDC chooses content-dependent cuts with a 128 KiB minimum, a 512 KiB target and a 1 MiB maximum. The last block may be shorter. Insertions can disrupt one cut and allow subsequent matching regions to align again.
2. **Repeat matching.** A sliding window indexes prior decoded blocks by their position. A CRC match only selects a candidate. The encoder compares every byte before emitting a backward distance. The decoder resolves references in order, sharing the previous block's storage.
3. **Shared history.** Each group can use the final 64 KiB of the preceding group's last decoded block as a raw Zstandard dictionary. A tail beginning with Zstandard's formatted dictionary magic is skipped. No external dictionary is needed.
4. **Representation choice.** The encoder first tries Zstandard level 3 and raw storage. For blocks of at least 512 bytes that still occupy at least 1% of their input, it screens possible filters on the first 16 KiB. It tries the best sample improvement on the whole block and retains it only when it beats the current result. The probe can miss structure later in the block.
5. **Parallel decoding.** Workers decompress literal blocks in a group against a shared immutable dictionary. The decoder then resolves references, validates lengths and checksums, and writes blocks in order. This permits references within a group without concurrent dependency traversal.

The [filters](crates/engine/examples/v6_lab/filters.rs) operate on bytes. There is no file-type promise. Page differencing subtracts the byte 4,096 positions earlier modulo 256 and reverses by adding it back. The branch filter recognizes x86-style E8/E9 byte patterns and adds the block-relative position after the four-byte operand modulo 2³². Both directions skip the operand. Coincidental patterns are reversible too. The 16-bit filter differences neighboring little-endian words modulo 2¹⁶. The 32-bit filter XORs neighboring bit patterns, preserving floating-point payloads exactly. Both distribute bytes into lanes and preserve unaligned prefixes and trailing partial words. The decoder uses the stored transform identifier and alignment.

## Limits and stream layout

The CLI accepts `control`, `adaptive` or `decode`, followed by an input file, new destination, thread count and memory target in MiB. Set 1–8 threads and 64–1024 MiB. For example, pass these arguments with a disposable copy of a file.

```powershell
& $lab adaptive artifacts/sample.bin artifacts/sample.q6lab 8 256
& $lab decode artifacts/sample.q6lab artifacts/restored.bin 4 256
```

The memory target governs the algorithm's working set. It reserves a quarter for history and selects at most eight blocks per group with a 16 MiB allowance per lane and 16 MiB of shared headroom. The pool uses the smaller of the requested threads and group width. Allocator, library, runtime and OS costs can vary. Measure actual peak RAM separately. The decoder requires a target at least as large as the frame's stored target, even when the encoder used a smaller thread count.

All integers are little-endian. The header contains the eight bytes `51 36 4c 41 42 0d 0a 01`, a 64-bit original byte count and a 32-bit memory target. Each group starts with a one-byte block count. Each block contains a one-byte kind, three 32-bit fields for decoded length, stored length and decoded CRC-32, then the payload. Kind 0 stores bytes, 1 uses ordinary Zstandard, 2 uses the shared dictionary, and 3 holds a 32-bit backward distance in blocks. Kinds 4–11 use Zstandard after page, branch, delta16 with two alignments or XOR32 with four alignments. A zero count ends the groups. The final CRC-32 covers the preceding stream bytes, including that zero. Checksums detect accidental corruption and do not authenticate data. Keep the lab limited to controlled inputs. The implementation validates its temporary output before publishing a decoded file to a new destination.
