# Why QFold v5 can recover the original bytes

**Algorithm and format created by [La2o](AUTHORS.md)** · [Wire format](QFOLD.md) · [Implementation examined](https://github.com/La2o/QuarkFold/tree/ae65fdca249a798dabc4f1525730dcb33ab62ccf/crates/engine/src) · [Measurements](BENCHMARKS.md)

QFold makes two decisions at different scales. Across files it chooses which bytes to store once and which to describe by reference. Within each block it chooses how to encode the resulting bytes. We can reason about these decisions separately.

**Main result.** Given stable inputs and correct matches, full extraction recovers each archived path, entry type and file byte. Selected extraction recovers the same bytes for the requested entries. Each block payload occupies at most its original length. The complete archive can grow because it also carries names, headers and an index.

This is a mathematical argument about the format and the writer's rules. It does not mechanically verify the Rust implementation or its dependencies.

## 1. Model and assumptions

Let $X$ be the ordered list of entries accepted by the [input scanner](crates/engine/src/pack.rs). Each entry has its relative UTF-8 path, a directory or regular-file kind, and, for a file, a finite byte string $x_i$. An empty file and an empty directory are distinct. We compare this logical tree, ignoring enumeration order on disk. Times are stored as clamped whole seconds. Permissions, ownership, links, sparse allocation, extended attributes and subsecond times are outside the claim.

Write $E$ for a successful v5 encoding and $D$ for full extraction of an intact archive. The theorem assumes the following.

1. The source is a stable snapshot across planning and writing. Checking size and modification time at the end cannot establish this on its own.
2. **Every accepted match is exact.** When the writer reuses a file or section on the strength of its length and SHA-256 digest, the source and destination ranges have identical bytes.
3. Underlying lossless primitives round-trip, including Zstandard and, if enabled, the outer encryption layer with the correct password. FastCDC produces an ordered, gap-free partition of each scanned file into disjoint, nonempty sections. Storage and I/O behave as specified.
4. The destination preserves path spelling and distinguishes all archived names. Extraction has a fresh destination in an existing writable parent. Staged files remain intact throughout extraction. Both sides have sufficient resources, compatible limits and supported inputs. Neither operation is cancelled.

The second assumption matters. There are $2^{264}$ possible 33-byte strings but at most $2^{256}$ SHA-256 digests. At least two different strings of that fixed length share a digest. If they occur as the only two small files in a v5 archive, the [small-file matcher](crates/engine/src/pack/v5.rs) would store the second as a copy of the first. Even a perfect check of the resulting archive would see exactly what the writer stored. This counting argument explains why a claim for **every** possible input would require a byte comparison before reuse or a different matching rule. An encoding without references needs no match assumption.

## 2. Each block has a left inverse

Let $B$ be one nonempty block. The header supplies its kind, original length and encoded length. The [writer](crates/engine/src/qf/encoder.rs) may skip candidates or stop searching early. The [reader](crates/engine/src/qf/decoder.rs) follows the recorded kind, so it never needs to reproduce the search.

**Lemma 1 — Signed residuals.** For a signed $w$-bit integer $d$, zigzag emits $2d$ if $d\ge0$ and $-2d-1$ otherwise. Even codes $2k$ decode to $k$. Odd codes $2k+1$ decode to $-k-1$. These cases partition the unsigned range, including the most negative signed value. Thus zigzag is bijective for both $w=16$ and $w=64$. When interpreting a modular difference as signed, decoding returns the same residue modulo $2^w$.

**Lemma 2 — Block reconstruction.** For every block kind the corresponding inverse reconstructs $B$.

- **0 · Stored.** The payload is $B$.
- **2 · Zstandard.** The result follows from the codec round-trip assumption.
- **3 · [16-bit differences](crates/engine/src/qf/delta.rs).** Read little-endian samples $s_i$ with initial predecessor zero. Store the zigzag code of $s_i-s_{i-1}$ modulo $2^{16}$ in two byte planes. After Zstandard decoding, pairing low and high bytes at the same index recovers each code. By Lemma 1, adding its decoded difference to the previous reconstructed sample recovers $s_i$ modulo $2^{16}$. Induction gives every sample. An unpaired final byte passes through unchanged.
- **4 · [Byte shuffle](crates/engine/src/qf/shuffle.rs).** For stride $s$, every offset $j$ has a unique quotient and remainder $j=qs+r$ with $0\le r<s$. The transform visits offsets by increasing $r$, then $q$, while $j<|B|$. This visits every offset exactly once, even for an incomplete last row. After Zstandard decoding, scattering in the same order inverts that permutation.
- **1 · [Numeric rows](crates/engine/src/qf/rows.rs).** See the derivation below.

### Numeric rows preserve spelling as well as value

Literal records are copied verbatim. A grouped record factors each line into the same literal fragments interleaved with runs of one to eighteen ASCII digits. Signs, separators and line endings remain in those fragments. A rejected candidate stays in the pending literal range until that range is emitted. Committing a group advances the range past exactly the bytes just represented. These ranges partition the block in order.

For row $i$ and column $j$, let $x$ be the unsigned value of its digits. Mode 0 packs $x$ directly. For modes 1 and 2 write $p=a+bi+\ell$, where $\ell=0$ in mode 1 and $\ell$ is the value in column $j-1$ of the same row in mode 2. The writer stores $a,b$ and the zigzag code of the signed representative of $x-p$ modulo $2^{64}$. By Lemma 1,

$$
\widehat{x} = p + (x-p) \pmod{2^{64}} = x.
$$

Mode 2 is forbidden in the first column. Induction from left to right therefore supplies the correct $\ell$ every time. The chosen bit width covers the largest code. Reading the specified number of fixed-width fields in the same low-bit-first order recovers every code. Width zero is valid exactly when every packed value is zero.

The column's minimum decimal width begins at zero for ordinary numbers or at the original length for a padded number. A new nonzero width can replace zero only if every preceding value already occupies at least that many digits. Once a width is set, any unpadded incoming value must also have at least that many digits. Conflicting padded widths end the group. Consequently decimal rendering with the stored minimum width reproduces every digit run, including leading zeros. Interleaving the unchanged fragments completes Lemma 2.

**Example.** The two fields `0042` and `1234` can share width four. Appending `7` to this group would reconstruct it as `0007`, so the encoder ends the group. It preserves `7` in a different group or as a literal.

### Ordered blocks reconstruct the physical stream

Let $P=B_1\Vert\cdots\Vert B_m$ be the stream before block compression. The writer queues results in submission order and emits from the front. Concatenating the inverses of Lemma 2 gives exactly $P$, regardless of completion order. For $m=0$ the concatenation is empty. Block CRCs and the stream CRC check the reconstructed bytes. The inverse identities above hold independently of those checks.

## 3. Reconstructing files from the stream

The [directory](crates/engine/src/indexed.rs) records each path, kind, size and auxiliary field in archive order. Its length-prefixed names and fixed-width fields parse uniquely. Let $p_i$ be the physical length of record $i$ in $P$. A regular file contributes its size, a directory or whole copy contributes zero, and a recipe contributes its encoded length. The starting offset is the prefix sum $\sum_{k<i}p_k$. Zero-length ranges can share a start without sharing any byte.

**Lemma 3 — References terminate.** Every reference targets an earlier ordinary file. The [planner](crates/engine/src/pack/sections.rs) publishes section origins only from ordinary files. If a whole-file match needs an earlier provisional recipe as its origin, that recipe becomes an ordinary file before emission. Small-file copies use the first occurrence. Thus every reference edge ends at a vertex with no outgoing edges. The maximum dependency depth is one. Each recipe operation emits a positive number of bytes and reduces its remaining output length, so the operation loop terminates.

The planner indexes sources at least 64 KiB long and only matches sections of at least 16 KiB. It budgets at most one million operations across retained recipes. A recipe made entirely of literals would exceed the original length because of its headers. It cannot pass the strict savings test in Section 4. Every retained recipe therefore has at least one copy and occupies at least $8+21=29$ bytes, satisfying the directory and recipe readers' lower bounds.

**Theorem 1 — Full extraction.** Under the assumptions in Section 1, $D(E(X))=X$.

*Proof.* The block argument supplies $P$, and the directory supplies its partition. Induct over entries, assuming the earlier entries have their original bytes.

| Record | Reconstruction |
|---|---|
| Directory | The path and kind recreate the directory, including an empty directory. |
| Ordinary file | Its range in $P$ contains exactly the bytes supplied to the writer, possibly zero bytes. |
| Whole copy | Lemma 3 supplies an earlier ordinary file. By induction its bytes are correct. The exact-match assumption identifies them with the current file. |
| Recipe | The planner partitions the input into consecutive sections. A literal emits the original range. A copy emits an equal range of an earlier ordinary file by Lemma 3, induction and the exact-match assumption. Merging adjacent literals or consecutive ranges of the same origin preserves concatenation. |

For a recipe, after each operation the produced prefix therefore equals the corresponding source prefix. The [recipe reader](crates/engine/src/read/recipe.rs) requires exact exhaustion of both the logical length and the encoded operations. This closes the entry induction. The empty prefix supplies the base case. $\square$

**Theorem 2 — Selected extraction.** Under the same assumptions, for a valid nonempty selection $S$ expanded to include selected directories' descendants, the restored entries equal the corresponding restriction of $X$, apart from parent folders needed to hold the selection.

*Proof.* The [range reader](crates/engine/src/read/v5.rs) maps block $j$ to its raw start $\sum_{k<j}|B_k|$ and header offset in the decrypted v5 stream of $8+\sum_{k<j}(13+c_k)$, where $c_k$ is its encoded payload length. Positive raw lengths give each physical stream byte a unique containing block. Lemma 2 recovers that block independently. Joining the requested slices across block boundaries gives the same range as reading $P$ sequentially. Apply Theorem 1's cases to these ranges. Whole copies and recipe operands read their ordinary sources directly without publishing unselected files. $\square$

Selection can still decode unrelated bytes that share a block with requested data. Listing checks the directory. Selected extraction checks the blocks it reads. A full **Test** checks the complete block stream and recipe structure, including the footer. Only a comparison with the original files also checks the original matching decisions.

## 4. Exact size and a break-even condition

Count bytes in the unencrypted v5 stream. Let $L$ be total logical file bytes, $R=|P|$, $m$ the block count, $D_c$ the compressed directory length and $A$ the archive length. For a recipe with $u$ literal operations containing $t$ bytes in total and $v$ copy operations, its length is

$$
r = 8 + 5u + t + 21v.
$$

The initial size takes eight bytes. Each operation has a one-byte tag and four-byte length. A copy adds two eight-byte fields. The current planner retains a recipe only when $r+8192<|x_i|$. A whole copy contributes zero physical bytes. Hence $R\le L$.

Let $z_j$ be the size of the ordinary Zstandard candidate actually tried on block $j$. The writer begins with the shorter of that candidate and the raw bytes. Any replacement must be shorter still, including the stride byte where applicable. Therefore $c_j\le\min(|B_j|,z_j)$. This comparison is local to the same block, settings and framing.

For $n$ entries with UTF-8 path lengths $h_i$, the uncompressed directory has $8+27n+\sum_i h_i+12m$ bytes. Its compressed length $D_c$ can differ in either direction. The signature takes 8 bytes, each block header 13, the stream end 13 and the trailer 56. Therefore

$$
A = 77 + 13m + D_c + \sum_j c_j
\le 77 + 13m + D_c + R
\le 77 + 13m + D_c + L.
$$

**When does the archive actually shrink?** Rearranging gives the exact criterion

$$
A<L \iff (L-R) + \sum_j (|B_j|-c_j) > 77+13m+D_c.
$$

The first term measures reuse across files. The second measures savings within blocks. Together they must pay for all framing and the compressed directory. A password envelope adds its own overhead outside this equation.

### Worked example

Two files named `a` and `b` each hold the same three bytes. The first is ordinary and the second is a copy. The writer emits one raw payload of three bytes. Thus $L=6$, $R=3$, $m=1$, and the raw directory length is $8+2(27+1)+12=76$. The archive occupies $93+D_c$ bytes. Deduplication halved the physical input, yet the archive is larger than the files. An archive containing only empty files has $m=0$ and still costs $77+D_c$ bytes.

### What follows for comparisons

A lossless encoder that round-trips all $n$-byte strings must assign them distinct outputs. There are $256^n$ inputs and only $(256^n-1)/255$ byte strings shorter than $n$ bytes. Universal shrinkage is impossible. This argument alone does not rank any two compressors. The block bound gives no guarantee against a single Zstandard stream with a different window, partition, history or metadata. Throughput and relative size require [measurements on specified inputs](BENCHMARKS.md).

## 5. Scope and reproducible checks

The applicable block inverses also cover v1–v4. Those formats use TAR framing, so the v5 directory, selection and size arguments do not apply to them. The proof covers intact archives and assumes correct primitive implementations. It establishes neither tamper resistance nor detection of every corruption.

Run these checks from the repository root with [the build prerequisites](CONTRIBUTING.md#build-and-test).

```sh
cargo test --release --locked -p quarkfold-engine --lib qf::
cargo test --release --locked -p quarkfold-engine --test indexed
```

The [block tests](crates/engine/src/qf.rs) check every 16-bit difference and each possible last-row length for strides 2 through 64. They also exercise ordering, CRCs and damaged frames. The [indexed tests](crates/engine/tests/indexed.rs) check full and selected restoration, references, encryption and damage outside a requested range. The test `v5_size_identity_and_direct_copy` independently reads the wire lengths and checks the example above, zero bytes, both sides of the 64 KiB matching threshold and a multi-block file. These finite cases can expose implementation errors. The argument above explains why the identities hold beyond those cases.
