# qf-deflate

The Deflate coder of QuarkFold, for ZIP, GZ and TAR.GZ. It has no dependencies and works on slices in memory.

```rust
use qf_deflate::{Decoder, Encoder, Status};

let data = b"an invented sentence, an invented sentence";
let mut packed = Vec::new();
// The first piece ends at a byte, the second may refer to it.
Encoder::new(6).compress(&data[..20], 0, false, &mut packed);
Encoder::new(9).compress(data, 20, true, &mut packed);

let mut out = [0; 42];
let (mut used, mut filled) = (0, 0);
let status = Decoder::new().decode(&packed, &mut used, &mut out, &mut filled)?;
assert_eq!((status, used, filled), (Status::Done, packed.len(), 42));
assert_eq!(&out, data);
# Ok::<(), qf_deflate::Invalid>(())
```

## Encoder

Levels 1 to 3 take the longest match unless one of the next positions has a better one. Levels 4 to 9 compute the cheapest way through all matches of a binary tree. From level 5 on they repeat that with the costs of the first result. Behind a long match they skip the search, except in data where long matches cover almost everything. All levels cut blocks where that saves bits, measured with the real size of codes and headers.

- **Pieces.** `compress` can end at the start of a byte, so threads can work on the pieces of one stream. A piece may use the 32 KiB before it.
- **Always the same bytes.** The output depends only on the level and the input: not on earlier calls, the processor or the number of threads.
- **Two offset codes.** Each block describes at least two codes for offsets, even if it has no match. The ZIP reader in Windows Explorer silently leaves out files without them. A test keeps this rule.
- **Cancel.** `compress_while` asks between blocks whether to go on, at least every 400 KB of input.
- **Memory.** In QuarkFold a worker takes about 16 to 20 MiB for levels 4 to 9 and 4 to 10 MiB for levels 1 to 3, its input and output included. Data with very many matches at each position took up to 24 MiB.

## Decoder

`Decoder` takes any split of input and output. Matches are copied inside the output slice, so there is no second window. A large stream needs a buffer with the last 32 KiB and room for more; a whole file or piece can be decoded into one slice. Invalid data gives an error, and data that is cut off gives `Status::NeedsInput`.

QuarkFold does not read archives with it yet, only its tests do.

## Unsafe code

There are two places: a prefetch, which cannot fail for any address, and the call of a function that was compiled for AVX2, after a check for AVX2. Both have a plain path for other processors with the same results. Everything else is safe Rust, the decoder without exception.

## Tests

```bash
cargo test --manifest-path vendor/qf-deflate/Cargo.toml --release
```

They compare both directions with zlib-rs, also for damaged and cut data, for every split of input and output, and for pieces.

## Sources

See [ATTRIBUTION.md](ATTRIBUTION.md).
