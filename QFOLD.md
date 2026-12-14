# QuarkFold v1 experimental file format

The `.qfold` extension identifies a QuarkFold archive. The uncompressed payload is one TAR stream. All fixed-width integers are little-endian and unsigned. The decoder rejects unknown versions. This is an experimental format and future revisions may differ.

## Framing

| Part | Layout |
|---|---|
| Signature | Eight bytes, hex `51 46 41 52 0d 0a 1a 01`. The last byte is the version. |
| Block | Kind (u8), original size (u32), encoded size (u32), CRC-32 (u32), encoded payload |
| End | `ff`, total original byte count (u64), CRC-32 (u32), end of file |

A block expands to 1–262144 bytes. Its stored size must be positive and at most its original size. Kind 0 stores raw bytes. Kind 1 uses the row encoding below. Kind 2 contains a Zstandard frame. Blocks are independent. A decoder must check each original length and CRC before returning the block. The final CRC covers the concatenated original bytes, including TAR padding. Both CRCs use the IEEE CRC-32 implemented by `crc32fast`. They detect accidental changes and do not authenticate the sender.

## Row encoding

Read records until the end of the block payload. Each starts with one byte.

- Zero introduces a literal record. Read its nonzero length (u32), then copy that many bytes.
- A value from 1 through 32 gives the number of numeric columns, N. Read the row count (u16, 4–8192), then N+1 literal fragments. Each fragment has a u16 length followed by the bytes. The combined fragment length is at most 4096. Read N numeric columns as described below.

Reconstruct each row in order, interleaving the first fragment, first number, second fragment, second number, and so on, ending with the last fragment. Fragments include original separators, signs, line endings and any non-ASCII bytes. The encoder only groups consecutive lines with matching fragments and reproducible padding. It preserves incomplete lines, oversized integers and other unmatched bytes as literals.

### Numeric columns

Each column starts with three u8 fields giving the minimum decimal width (0–18), prediction mode (0–2) and bit width (0–64). Modes 1 and 2 then include a base and step (two u64 fields). The bitstream contains one value per row in order. Take low bits first, consuming the least significant bit of each byte first. Skip zero padding to the next byte at the end of each column. A zero-bit field means all values are zero.

For zero-based row index `i` and packed value `v`, use arithmetic modulo 2^64.

| Mode | Reconstructed value |
|---|---|
| 0 | `v` |
| 1 | `base + step * i + unzigzag(v)` |
| 2 | `left[i] + base + step * i + unzigzag(v)` |

Here `unzigzag(v) = (v >> 1) XOR (0 - (v AND 1))`. Mode 2 requires a preceding column and uses its reconstructed numeric value for the same row. The maximum value is 999999999999999999. Render in decimal with leading zeros up to the minimum width. The encoder derives base and step from the first two values or the first two differences from the left column. It compares actual encoded byte counts, including the 16 bytes of prediction parameters.

## Example

For rows containing `start=800 end=843`, `start=512 end=555` and `start=908 end=951`, the second number is always the first plus 43. With enough similar rows the second column uses mode 2, base 43, step 0 and no residual bits. Rows with changing differences can use a nonzero step or packed residuals. An input consisting of only these three lines stays below the four-row threshold.

## Related work and limits

QuarkFold's row encoder is implemented in [Rust](crates/engine/src/qf/rows.rs). Template extraction, correlations between fields and numeric compression have earlier examples in [LogReducer](https://www.usenix.org/conference/fast21/presentation/wei) and [numeric token parsing for logs](https://arxiv.org/abs/2408.05760). This project makes no claim of research priority. Row prediction helps some structured data and adds CPU cost. Repeated text, noisy data and short records can work better with standard codecs. See [benchmarks](BENCHMARKS.md).
