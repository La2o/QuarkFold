//! BLAKE2sp with a 32-byte digest, the hash RAR 5 stores for files archived with `-htb`.
//!
//! BLAKE2s is written from RFC 7693. BLAKE2sp runs eight BLAKE2s leaves (fanout 8, depth 2, leaf i
//! at node offset i, the last leaf marked as the last node) over 64-byte blocks dealt out in turn,
//! and hashes the eight leaf digests with a root node; the tree parameters follow libarchive's
//! bundled BLAKE2 reference code (archive_blake2sp_ref.c, Samuel Neves, used under CC0 1.0).

const IV: [u32; 8] = [
    0x6A09_E667,
    0xBB67_AE85,
    0x3C6E_F372,
    0xA54F_F53A,
    0x510E_527F,
    0x9B05_688C,
    0x1F83_D9AB,
    0x5BE0_CD19,
];

const SIGMA: [[usize; 16]; 10] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
    [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4],
    [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8],
    [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13],
    [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9],
    [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11],
    [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10],
    [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5],
    [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0],
];

const BLOCK: usize = 64;
const OUT: usize = 32;
const DEGREE: usize = 8;

/// One BLAKE2s instance with the parameter block of a BLAKE2sp node.
#[derive(Clone)]
struct Blake2s {
    h: [u32; 8],
    t: [u32; 2],
    buf: [u8; BLOCK],
    buflen: usize,
    last_node: bool,
}

impl Blake2s {
    /// `node_offset` is the leaf number (0 for the root); `node_depth` is 0 for leaves, 1 for the
    /// root.
    fn new(node_offset: u32, node_depth: u8) -> Self {
        // Parameter block (RFC 7693 section 2.5 and the BLAKE2 tree mode): digest length 32,
        // key length 0, fanout 8, depth 2; leaf length 0; node offset; node depth; inner length 32.
        let p0 = OUT as u32 | (DEGREE as u32) << 16 | 2 << 24;
        let p3 = u32::from(node_depth) << 16 | (OUT as u32) << 24;
        let mut h = IV;
        h[0] ^= p0;
        h[2] ^= node_offset;
        h[3] ^= p3;
        Self {
            h,
            t: [0; 2],
            buf: [0; BLOCK],
            buflen: 0,
            last_node: false,
        }
    }

    fn increment(&mut self, n: u32) {
        self.t[0] = self.t[0].wrapping_add(n);
        if self.t[0] < n {
            self.t[1] = self.t[1].wrapping_add(1);
        }
    }

    fn compress(&mut self, block: &[u8; BLOCK], last: bool) {
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            *w = u32::from_le_bytes([
                block[4 * i],
                block[4 * i + 1],
                block[4 * i + 2],
                block[4 * i + 3],
            ]);
        }
        let mut v = [0u32; 16];
        v[..8].copy_from_slice(&self.h);
        v[8..].copy_from_slice(&IV);
        v[12] ^= self.t[0];
        v[13] ^= self.t[1];
        if last {
            v[14] = !v[14];
            if self.last_node {
                v[15] = !v[15];
            }
        }
        #[inline(always)]
        fn g(v: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, x: u32, y: u32) {
            v[a] = v[a].wrapping_add(v[b]).wrapping_add(x);
            v[d] = (v[d] ^ v[a]).rotate_right(16);
            v[c] = v[c].wrapping_add(v[d]);
            v[b] = (v[b] ^ v[c]).rotate_right(12);
            v[a] = v[a].wrapping_add(v[b]).wrapping_add(y);
            v[d] = (v[d] ^ v[a]).rotate_right(8);
            v[c] = v[c].wrapping_add(v[d]);
            v[b] = (v[b] ^ v[c]).rotate_right(7);
        }
        for s in &SIGMA {
            g(&mut v, 0, 4, 8, 12, m[s[0]], m[s[1]]);
            g(&mut v, 1, 5, 9, 13, m[s[2]], m[s[3]]);
            g(&mut v, 2, 6, 10, 14, m[s[4]], m[s[5]]);
            g(&mut v, 3, 7, 11, 15, m[s[6]], m[s[7]]);
            g(&mut v, 0, 5, 10, 15, m[s[8]], m[s[9]]);
            g(&mut v, 1, 6, 11, 12, m[s[10]], m[s[11]]);
            g(&mut v, 2, 7, 8, 13, m[s[12]], m[s[13]]);
            g(&mut v, 3, 4, 9, 14, m[s[14]], m[s[15]]);
        }
        for i in 0..8 {
            self.h[i] ^= v[i] ^ v[i + 8];
        }
    }

    /// Adds data. The last block is held back until more data comes or `finish` is called,
    /// because the final block is compressed with the final flag.
    fn update(&mut self, mut data: &[u8]) {
        if data.is_empty() {
            return;
        }
        let fill = BLOCK - self.buflen;
        if data.len() > fill {
            self.buf[self.buflen..].copy_from_slice(&data[..fill]);
            self.buflen = 0;
            self.increment(BLOCK as u32);
            let block = self.buf;
            self.compress(&block, false);
            data = &data[fill..];
            while data.len() > BLOCK {
                self.increment(BLOCK as u32);
                let mut block = [0u8; BLOCK];
                block.copy_from_slice(&data[..BLOCK]);
                self.compress(&block, false);
                data = &data[BLOCK..];
            }
        }
        self.buf[self.buflen..self.buflen + data.len()].copy_from_slice(data);
        self.buflen += data.len();
    }

    fn finish(mut self) -> [u8; OUT] {
        self.increment(self.buflen as u32);
        for b in &mut self.buf[self.buflen..] {
            *b = 0;
        }
        let block = self.buf;
        self.compress(&block, true);
        let mut out = [0u8; OUT];
        for (i, w) in self.h.iter().enumerate() {
            out[4 * i..4 * i + 4].copy_from_slice(&w.to_le_bytes());
        }
        out
    }
}

/// BLAKE2sp-256, fed in any number of pieces. The eight leaves are computed side by side.
#[derive(Clone)]
pub(crate) struct Blake2sp {
    /// Word `i` of all leaves.
    h: [[u32; DEGREE]; 8],
    /// Bytes that each leaf has taken.
    taken: u64,
    buf: [u8; 2 * STRIPE],
    buflen: usize,
}

const STRIPE: usize = DEGREE * BLOCK;

impl Blake2sp {
    pub(crate) fn new() -> Self {
        let leaves: [Blake2s; DEGREE] = std::array::from_fn(|i| Blake2s::new(i as u32, 0));
        Self {
            h: std::array::from_fn(|w| std::array::from_fn(|i| leaves[i].h[w])),
            taken: 0,
            buf: [0; 2 * STRIPE],
            buflen: 0,
        }
    }

    pub(crate) fn update(&mut self, mut data: &[u8]) {
        // The last block of each leaf is special. Only take a stripe if another whole one is
        // there, so that no leaf can end with it.
        while self.buflen + data.len() >= 2 * STRIPE {
            if self.buflen == 0 {
                let whole = data.len() / STRIPE - 1;
                let (now, rest) = data.split_at(whole * STRIPE);
                stripes(&mut self.h, &mut self.taken, now);
                data = rest;
                continue;
            }
            let fill = STRIPE.saturating_sub(self.buflen);
            self.buf[self.buflen..self.buflen + fill].copy_from_slice(&data[..fill]);
            data = &data[fill..];
            self.buflen += fill;
            stripes(&mut self.h, &mut self.taken, &self.buf[..STRIPE]);
            self.buf.copy_within(STRIPE..self.buflen, 0);
            self.buflen -= STRIPE;
        }
        self.buf[self.buflen..self.buflen + data.len()].copy_from_slice(data);
        self.buflen += data.len();
    }

    pub(crate) fn finish(self) -> [u8; OUT] {
        let mut root = Blake2s::new(0, 1);
        root.last_node = true;
        for i in 0..DEGREE {
            let mut leaf = Blake2s::new(i as u32, 0);
            leaf.last_node = i == DEGREE - 1;
            leaf.h = std::array::from_fn(|w| self.h[w][i]);
            leaf.t = [self.taken as u32, (self.taken >> 32) as u32];
            for stripe in self.buf[..self.buflen].chunks(STRIPE) {
                if let Some(block) = stripe.chunks(BLOCK).nth(i) {
                    leaf.update(block);
                }
            }
            root.update(&leaf.finish());
        }
        root.finish()
    }
}

fn stripes(h: &mut [[u32; DEGREE]; 8], taken: &mut u64, data: &[u8]) {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::is_x86_feature_detected as has;
        if has!("avx2") {
            if has!("avx512f") && has!("avx512vl") {
                // SAFETY: the processor has all three.
                return unsafe { wide::avx512(h, taken, data) };
            }
            // SAFETY: the processor has AVX2.
            return unsafe { wide::avx2(h, taken, data) };
        }
    }
    stripes_plain(h, taken, data);
}

fn plain(stripe: &[u8; STRIPE]) -> [[u32; DEGREE]; 16] {
    std::array::from_fn(|w| {
        std::array::from_fn(|i| {
            let at = i * BLOCK + 4 * w;
            u32::from_le_bytes([stripe[at], stripe[at + 1], stripe[at + 2], stripe[at + 3]])
        })
    })
}

#[cfg(target_arch = "x86_64")]
mod wide {
    use super::{BLOCK, DEGREE, IV, SIGMA, STRIPE};
    use std::arch::x86_64::*;

    /// One of the two versions. `$turn` rotates each word to the right.
    macro_rules! version {
        ($name:ident, $features:literal, $turn:ident) => {
            #[target_feature(enable = $features)]
            pub(super) fn $name(h: &mut [[u32; DEGREE]; 8], taken: &mut u64, data: &[u8]) {
                let mut state = h.each_ref().map(|row| load(row));
                for stripe in data.as_chunks::<STRIPE>().0 {
                    *taken += BLOCK as u64;
                    let m = turned(stripe);
                    let [mut a0, mut a1, mut a2, mut a3, mut b0, mut b1, mut b2, mut b3] = state;
                    let [mut c0, mut c1, mut c2, mut c3, mut d0, mut d1, mut d2, mut d3] =
                        IV.map(|word| _mm256_set1_epi32(word as i32));
                    d0 = _mm256_xor_si256(d0, _mm256_set1_epi32(*taken as i32));
                    d1 = _mm256_xor_si256(d1, _mm256_set1_epi32((*taken >> 32) as i32));
                    macro_rules! g {
                        ($r:literal, $i:literal, $a:ident, $b:ident, $c:ident, $d:ident) => {
                            let (x, y) = (m[SIGMA[$r][2 * $i]], m[SIGMA[$r][2 * $i + 1]]);
                            $a = _mm256_add_epi32(_mm256_add_epi32($a, x), $b);
                            $d = $turn!(_mm256_xor_si256($d, $a), 16);
                            $c = _mm256_add_epi32($c, $d);
                            $b = $turn!(_mm256_xor_si256($b, $c), 12);
                            $a = _mm256_add_epi32(_mm256_add_epi32($a, y), $b);
                            $d = $turn!(_mm256_xor_si256($d, $a), 8);
                            $c = _mm256_add_epi32($c, $d);
                            $b = $turn!(_mm256_xor_si256($b, $c), 7);
                        };
                    }
                    macro_rules! round {
                        ($r:literal) => {
                            g!($r, 0, a0, b0, c0, d0);
                            g!($r, 1, a1, b1, c1, d1);
                            g!($r, 2, a2, b2, c2, d2);
                            g!($r, 3, a3, b3, c3, d3);
                            g!($r, 4, a0, b1, c2, d3);
                            g!($r, 5, a1, b2, c3, d0);
                            g!($r, 6, a2, b3, c0, d1);
                            g!($r, 7, a3, b0, c1, d2);
                        };
                    }
                    round!(0);
                    round!(1);
                    round!(2);
                    round!(3);
                    round!(4);
                    round!(5);
                    round!(6);
                    round!(7);
                    round!(8);
                    round!(9);
                    let (low, high) = ([a0, a1, a2, a3, b0, b1, b2, b3], [c0, c1, c2, c3, d0, d1, d2, d3]);
                    for ((s, l), u) in state.iter_mut().zip(low).zip(high) {
                        *s = _mm256_xor_si256(*s, _mm256_xor_si256(l, u));
                    }
                }
                for (row, s) in h.iter_mut().zip(state) {
                    // SAFETY: a row has 32 bytes, and the store needs no alignment.
                    unsafe { _mm256_storeu_si256(row.as_mut_ptr().cast(), s) };
                }
            }
        };
    }

    macro_rules! shifts {
        ($x:expr, 16) => {
            _mm256_shuffle_epi8($x, bytes(2))
        };
        ($x:expr, 8) => {
            _mm256_shuffle_epi8($x, bytes(1))
        };
        ($x:expr, $n:literal) => {{
            let x = $x;
            _mm256_or_si256(
                _mm256_srli_epi32::<$n>(x),
                _mm256_slli_epi32::<{ 32 - $n }>(x),
            )
        }};
    }
    macro_rules! rotations {
        ($x:expr, $n:literal) => {
            _mm256_ror_epi32::<$n>($x)
        };
    }
    version!(avx2, "avx2", shifts);
    version!(avx512, "avx2,avx512f,avx512vl", rotations);

    /// The places of the bytes in words that turn right by `n` bytes.
    #[target_feature(enable = "avx2")]
    #[inline]
    fn bytes(n: i32) -> __m256i {
        let word = |i: i32| {
            i32::from_le_bytes(std::array::from_fn(|k| (4 * i + (k as i32 + n) % 4) as u8))
        };
        _mm256_setr_epi32(
            word(0),
            word(1),
            word(2),
            word(3),
            word(0),
            word(1),
            word(2),
            word(3),
        )
    }

    #[target_feature(enable = "avx2")]
    #[inline]
    fn load(row: &[u32; DEGREE]) -> __m256i {
        // SAFETY: a row has 32 bytes, and the load needs no alignment.
        unsafe { _mm256_loadu_si256(row.as_ptr().cast()) }
    }

    /// Word `w` of all leaves' blocks, for each `w`.
    #[target_feature(enable = "avx2")]
    #[inline]
    fn turned(stripe: &[u8; STRIPE]) -> [__m256i; 16] {
        let mut out = [_mm256_setzero_si256(); 16];
        for half in 0..2 {
            let r: [__m256i; 8] = std::array::from_fn(|i| {
                // SAFETY: each block has two halves of 32 bytes, and the load needs no alignment.
                unsafe { _mm256_loadu_si256(stripe.as_ptr().add(i * BLOCK + half * 32).cast()) }
            });
            // Pairs of words, then of pairs, then of halves.
            let a: [__m256i; 8] = std::array::from_fn(|i| {
                let (x, y) = (r[i & 6], r[i | 1]);
                match i & 1 {
                    0 => _mm256_unpacklo_epi32(x, y),
                    _ => _mm256_unpackhi_epi32(x, y),
                }
            });
            let b: [__m256i; 8] = std::array::from_fn(|i| {
                let (x, y) = (a[(i & 4) | (i >> 1 & 1)], a[(i & 4) | 2 | (i >> 1 & 1)]);
                match i & 1 {
                    0 => _mm256_unpacklo_epi64(x, y),
                    _ => _mm256_unpackhi_epi64(x, y),
                }
            });
            for i in 0..4 {
                out[half * 8 + i] = _mm256_permute2x128_si256::<0x20>(b[i], b[i + 4]);
                out[half * 8 + i + 4] = _mm256_permute2x128_si256::<0x31>(b[i], b[i + 4]);
            }
        }
        out
    }
}

/// For all other processors.
fn stripes_plain(h: &mut [[u32; DEGREE]; 8], taken: &mut u64, data: &[u8]) {
    type Lanes = [u32; DEGREE];
    #[inline(always)]
    fn add(a: Lanes, b: Lanes) -> Lanes {
        std::array::from_fn(|i| a[i].wrapping_add(b[i]))
    }
    #[inline(always)]
    fn turn<const N: u32>(a: Lanes, b: Lanes) -> Lanes {
        std::array::from_fn(|i| (a[i] ^ b[i]).rotate_right(N))
    }
    #[inline(always)]
    fn g(v: &mut [Lanes; 16], [a, b, c, d]: [usize; 4], x: Lanes, y: Lanes) {
        v[a] = add(add(v[a], v[b]), x);
        v[d] = turn::<16>(v[d], v[a]);
        v[c] = add(v[c], v[d]);
        v[b] = turn::<12>(v[b], v[c]);
        v[a] = add(add(v[a], v[b]), y);
        v[d] = turn::<8>(v[d], v[a]);
        v[c] = add(v[c], v[d]);
        v[b] = turn::<7>(v[b], v[c]);
    }
    for stripe in data.as_chunks::<STRIPE>().0 {
        *taken += BLOCK as u64;
        let m = plain(stripe);
        let mut v = [[0; DEGREE]; 16];
        v[..8].copy_from_slice(h);
        for (v, iv) in v[8..].iter_mut().zip(IV) {
            *v = [iv; DEGREE];
        }
        v[12] = v[12].map(|x| x ^ *taken as u32);
        v[13] = v[13].map(|x| x ^ (*taken >> 32) as u32);
        for s in &SIGMA {
            g(&mut v, [0, 4, 8, 12], m[s[0]], m[s[1]]);
            g(&mut v, [1, 5, 9, 13], m[s[2]], m[s[3]]);
            g(&mut v, [2, 6, 10, 14], m[s[4]], m[s[5]]);
            g(&mut v, [3, 7, 11, 15], m[s[6]], m[s[7]]);
            g(&mut v, [0, 5, 10, 15], m[s[8]], m[s[9]]);
            g(&mut v, [1, 6, 11, 12], m[s[10]], m[s[11]]);
            g(&mut v, [2, 7, 8, 13], m[s[12]], m[s[13]]);
            g(&mut v, [3, 4, 9, 14], m[s[14]], m[s[15]]);
        }
        for i in 0..8 {
            h[i] = std::array::from_fn(|k| h[i][k] ^ v[i][k] ^ v[i + 8][k]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// BLAKE2s-256 with the plain sequential parameter block, to check the compression function
    /// against RFC 7693's example.
    fn blake2s_256(data: &[u8]) -> [u8; OUT] {
        let mut s = Blake2s::new(0, 0);
        // Undo the tree parameters: fanout 1, depth 1, inner length 0.
        s.h = IV;
        s.h[0] ^= 0x0101_0020;
        s.update(data);
        s.finish()
    }

    #[test]
    fn rfc7693_abc() {
        assert_eq!(
            hex(&blake2s_256(b"abc")),
            "508c5e8c327c14e2e1a72ba34eeb452f37458b209ed63a294d999b4c86675982"
        );
    }

    /// The wide code and the plain one, which other processors use, agree.
    #[test]
    fn the_plain_code_makes_the_same_digest() {
        let data: Vec<u8> = (0..4096u32).map(|i| (i * 7 ^ (i >> 3)) as u8).collect();
        type Code = fn(&mut [[u32; DEGREE]; 8], &mut u64, &[u8]);
        // The count of the bytes carries into its upper half on the way.
        let run = |code: Code| {
            let (mut h, mut taken) = (Blake2sp::new().h, u64::from(u32::MAX) - 127);
            code(&mut h, &mut taken, &data);
            (h, taken)
        };
        let expected = run(stripes_plain);
        assert_eq!(run(stripes), expected);
        // The best processors would never try the code for the others.
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: the processor has AVX2.
            assert_eq!(
                run(|h, n, data| unsafe { wide::avx2(h, n, data) }),
                expected
            );
        }
    }

    #[test]
    fn pieces_do_not_change_the_digest() {
        let data: Vec<u8> = (0..5000u32).map(|i| (i ^ (i >> 5)) as u8).collect();
        let mut whole = Blake2sp::new();
        whole.update(&data);
        let whole = whole.finish();
        for step in [1usize, 3, 63, 64, 65, 511, 512, 513, 1000] {
            let mut h = Blake2sp::new();
            for piece in data.chunks(step) {
                h.update(piece);
            }
            assert_eq!(h.finish(), whole, "pieces of {step}");
        }
    }
}
