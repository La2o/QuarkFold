# ms-cabinet 0.1.5, QuarkFold fork

The CAB library by the windows-uup contributors, from [CaddyGlow/ms-cabinet](https://github.com/CaddyGlow/ms-cabinet). It keeps its [MIT license](LICENSE) and the [notice for the checksum code from cab](LICENSE-cab-MIT.txt). The library sources are those of the crates.io package. The command line programs, their `cli` feature, the examples, benchmarks and tests are left out, and the manifest is shorter.

QuarkFold changes one thing in the reader. Each place in the code has a comment that starts with `QuarkFold:`.

- **A folder is decoded once.** Upstream starts a new decoder at the first block of the folder for every member, so the time grows with the square of the number of files in it. Here `Cabinet` keeps the decoder after a member. A later member of the same folder continues from there, also when members between them are not read. A member that starts before the last decoded block, a member of another folder and any error start a new decoder.
- **`Cabinet::decoding_order`** lists the members by folder and position, for cabinets whose directory has another order.

Block checksums, limits and decoded bytes are unchanged. `cabinet_folders_are_decoded_once` in [cabinet.rs](../../crates/engine/tests/cabinet.rs) checks this. The decompressors themselves are in [ms-compress](https://github.com/CaddyGlow/ms-compress), which is used unmodified from crates.io.

To go back to the published crate, set `ms-cabinet = { version = "0.1.5", default-features = false, features = ["mszip", "lzx", "quantum"] }` in `crates/engine/Cargo.toml`, delete this folder, remove the two uses of `decoding_order` and refresh the lock files.
