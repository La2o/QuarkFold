//! Reed-Solomon over GF(2^16). Any `r` repair pieces replace any `r` lost ones.
//!
//! The field is GF(2)[x] / (x^16 + x^5 + x^3 + x^2 + 1). Bit i of a number
//! stands for BASIS[i], so number 1 is the one of the field and addition is
//! XOR. With `rows` = 2^k, data piece i has the number X = rows + i and repair
//! piece j is the sum over all data pieces of data_i * (X >> k) / (X + j).
//! That is a Cauchy matrix with scaled columns, which can always be solved.
//! Its columns also belong to an additive Fourier transform, so making repair
//! pieces takes about log2(rows) steps for each piece instead of `rows`
//! (Lin, Chung and Han 2014, as in the Leopard library).
//!
//! Safe Rust has no byte shuffles here. A cell therefore stores its symbols in
//! 16 planes, and a multiplication only XORs whole planes.
use super::*;
use std::sync::LazyLock;

pub(super) const CELL: usize = 4096;
const PLANE: usize = CELL / 16;
/// Row r names the input planes that add up to output plane r.
type Matrix = [u16; 16];

// A Cantor basis: b[i + 1]^2 + b[i + 1] = b[i].
const BASIS: [u16; 16] = [
    0x0001, 0xacca, 0x3c0e, 0x163e, 0xc582, 0xed2e, 0x914c, 0x4012, 0x6c98, 0x10d8, 0x6a72, 0xb900,
    0xfdb8, 0xfb34, 0xff38, 0x991e,
];
const ORDER: u32 = 65_535;

struct Field {
    log: Vec<u16>,
    exp: Vec<u16>,
    /// Multiplication by 1 << i. The matrix of any number is a sum of these.
    powers: [Matrix; 16],
}

static FIELD: LazyLock<Field> = LazyLock::new(|| {
    let mut plain = vec![0u16; 1 << 16];
    let mut x = 1u32;
    for i in 0..ORDER {
        plain[x as usize] = i as u16;
        x <<= 1;
        if x >> 16 != 0 {
            x ^= 0x1002d;
        }
    }
    let mut field = Field {
        log: vec![0; 1 << 16],
        exp: vec![0; ORDER as usize],
        powers: [[0; 16]; 16],
    };
    for n in 1..=u16::MAX {
        let element = (0..16)
            .filter(|i| n >> i & 1 != 0)
            .fold(0, |sum, i| sum ^ BASIS[i]);
        field.log[n as usize] = plain[element as usize];
        field.exp[plain[element as usize] as usize] = n;
    }
    for by in 0..16 {
        for plane in 0..16 {
            let product = field.power(field.log(1 << by) + field.log(1 << plane));
            for (r, row) in field.powers[by].iter_mut().enumerate() {
                *row |= (product >> r & 1) << plane;
            }
        }
    }
    field
});

impl Field {
    fn log(&self, n: usize) -> u32 {
        debug_assert!(n != 0);
        self.log[n].into()
    }

    fn power(&self, log: u32) -> u16 {
        self.exp[(log % ORDER) as usize]
    }

    fn matrix(&self, n: u16) -> Matrix {
        let mut sum = [0; 16];
        for (i, power) in self.powers.iter().enumerate() {
            if n >> i & 1 != 0 {
                for (row, add) in sum.iter_mut().zip(power) {
                    *row ^= add;
                }
            }
        }
        sum
    }
}

fn add(out: &mut [u8], data: &[u8]) {
    for (out, byte) in out.iter_mut().zip(data) {
        *out ^= byte;
    }
}

/// Add `data` times the number of the matrix to `out`. Both are one cell.
fn add_product(out: &mut [u8], data: &[u8], by: &Matrix) {
    let planes = data.as_chunks::<PLANE>().0;
    for (out, row) in out.as_chunks_mut::<PLANE>().0.iter_mut().zip(by) {
        let mut left = *row;
        let mut next = || {
            let plane = &planes[left.trailing_zeros() as usize];
            left &= left - 1;
            plane
        };
        // Four at once saves most loads and stores of the sum.
        for _ in 0..row.count_ones() / 4 {
            let (a, b, c, d) = (next(), next(), next(), next());
            for i in 0..PLANE {
                out[i] ^= a[i] ^ b[i] ^ c[i] ^ d[i];
            }
        }
        for _ in 0..row.count_ones() % 4 {
            add(out, next());
        }
    }
}

// Small transforms fit the cache of one core and stay on it.
const SERIAL: usize = 64 * CELL;

/// One step between the two halves of a transform.
fn halves(cells: &mut [u8], step: impl Fn(&mut [u8], &mut [u8]) + Sync) {
    let serial = cells.len() <= SERIAL;
    let (low, high) = cells.split_at_mut(cells.len() / 2);
    if serial {
        for (low, high) in low.chunks_mut(CELL).zip(high.chunks_mut(CELL)) {
            step(low, high);
        }
    } else {
        low.par_chunks_mut(CELL)
            .zip(high.par_chunks_mut(CELL))
            .with_min_len(16)
            .for_each(|(low, high)| step(low, high));
    }
}

fn both(cells: &mut [u8], first: usize, f: fn(&mut [u8], usize)) {
    let half = cells.len() / 2;
    let serial = cells.len() <= SERIAL;
    let (low, high) = cells.split_at_mut(half);
    let second = first + half / CELL;
    if serial {
        f(low, first);
        f(high, second);
    } else {
        rayon::join(|| f(low, first), || f(high, second));
    }
}

/// From values at the numbers first.. to coefficients. The number of cells is
/// a power of two that divides `first`.
fn inverse(cells: &mut [u8], first: usize) {
    if cells.len() > CELL {
        both(cells, first, inverse);
        let by = FIELD.matrix((first / (cells.len() / CELL / 2)) as u16);
        halves(cells, |low, high| {
            add(high, low);
            add_product(low, high, &by);
        });
    }
}

/// From coefficients to values at the numbers first..
fn forward(cells: &mut [u8], first: usize) {
    if cells.len() > CELL {
        let by = FIELD.matrix((first / (cells.len() / CELL / 2)) as u16);
        halves(cells, |low, high| {
            add_product(low, high, &by);
            add(high, low);
        });
        both(cells, first, forward);
    }
}

/// Makes the repair pieces of one group from its data pieces in order.
/// Cell c of all pieces lies together, because each cell is independent.
pub(super) struct Coder {
    rows: usize,
    piece: usize,
    sums: Vec<u8>,
    work: Vec<u8>,
    next: usize,
}

impl Coder {
    /// `repair` is the largest number of repair pieces in a group.
    pub(super) fn new(repair: usize, piece: usize) -> Self {
        let rows = repair.next_power_of_two();
        Self {
            rows,
            piece,
            sums: vec![0; rows * piece],
            work: vec![0; rows * piece],
            next: 0,
        }
    }

    pub(super) fn start(&mut self) {
        self.sums.fill(0);
        self.work.fill(0);
        self.next = 0;
    }

    /// Add the next data piece. A short one ends in zeros, a lost one is empty.
    pub(super) fn push(&mut self, data: &[u8]) {
        let slot = self.next % self.rows;
        for (i, part) in data.chunks(CELL).enumerate() {
            let start = (i * self.rows + slot) * CELL;
            self.work[start..start + part.len()].copy_from_slice(part);
        }
        self.next += 1;
        if slot + 1 == self.rows {
            self.block();
        }
    }

    fn block(&mut self) {
        let column = self.rows * CELL;
        let first = self.next.next_multiple_of(self.rows);
        self.work
            .par_chunks_mut(column)
            .zip(self.sums.par_chunks_mut(column))
            .for_each(|(work, sums)| {
                inverse(work, first);
                add(sums, work);
                work.fill(0);
            });
    }

    pub(super) fn finish(&mut self) {
        if !self.next.is_multiple_of(self.rows) {
            self.block();
        }
        let column = self.rows * CELL;
        self.sums
            .par_chunks_mut(column)
            .for_each(|sums| forward(sums, 0));
    }

    fn cells(rows: usize, piece: usize, row: usize) -> impl Iterator<Item = usize> {
        (0..piece / CELL).map(move |i| (i * rows + row) * CELL)
    }

    /// Copy repair piece `row` after `finish`.
    pub(super) fn repair(&self, row: usize, out: &mut [u8]) {
        for (part, start) in out
            .chunks_mut(CELL)
            .zip(Self::cells(self.rows, self.piece, row))
        {
            part.copy_from_slice(&self.sums[start..start + CELL]);
        }
    }

    /// Add the stored repair piece `row` after `finish`. What remains is the
    /// share of the lost data pieces.
    pub(super) fn compare(&mut self, row: usize, stored: &[u8]) {
        for (part, start) in stored
            .chunks(CELL)
            .zip(Self::cells(self.rows, self.piece, row))
        {
            add(&mut self.sums[start..start + CELL], part);
        }
    }

    /// Restore the lost data pieces from as many compared repair pieces. This
    /// can take longer than reading the group, so it adds `bytes` to the progress.
    pub(super) fn solve(
        &mut self,
        lost: &[usize],
        from: &[usize],
        bytes: u64,
        job: &Job,
    ) -> Result<()> {
        assert!(lost.len() == from.len() && lost.len() <= self.rows);
        let field = &*FIELD;
        let shift = self.rows.trailing_zeros();
        let points: Vec<usize> = lost.iter().map(|i| i + self.rows).collect();
        // The inverse of a Cauchy matrix has a closed form. Numbers of points
        // and rows never meet, so no factor is zero.
        let all = |n: usize, others: &[usize]| -> u64 {
            let logs = others.iter().filter(|&&o| o != n);
            logs.map(|o| u64::from(field.log(n ^ o))).sum()
        };
        let order = u64::from(ORDER);
        let negate = |log: u64| (order - log % order) as u32;
        let left: Vec<u32> = points
            .par_iter()
            .map(|&x| {
                let scale = u64::from(field.log(x >> shift));
                (all(x, from) % order) as u32 + negate(all(x, &points) + scale)
            })
            .collect();
        let right: Vec<u32> = from
            .par_iter()
            .map(|&y| (all(y, &points) % order) as u32 + negate(all(y, from)))
            .collect();
        let column = self.rows * CELL;
        let cells = (lost.len() * self.piece / CELL).max(1) as u64;
        job.done.fetch_add(bytes % cells, Relaxed);
        self.work
            .par_chunks_mut(column)
            .zip(self.sums.par_chunks(column))
            .try_for_each(|(work, sums)| {
                work.par_chunks_mut(CELL)
                    .zip(points.par_iter().zip(&left))
                    .try_for_each(|(out, (x, left))| -> Result<()> {
                        job.check()?;
                        out.fill(0);
                        for (y, right) in from.iter().zip(&right) {
                            let by = left + right + negate(field.log(x ^ y).into());
                            let by = field.matrix(field.power(by));
                            add_product(out, &sums[y * CELL..(y + 1) * CELL], &by);
                        }
                        job.done.fetch_add(bytes / cells, Relaxed);
                        Ok(())
                    })
            })
    }

    /// Copy the lost piece at position `i` of the list given to `solve`.
    pub(super) fn solved(&self, i: usize, out: &mut [u8]) {
        for (part, start) in out
            .chunks_mut(CELL)
            .zip(Self::cells(self.rows, self.piece, i))
        {
            part.copy_from_slice(&self.work[start..start + part.len()]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(a: usize, b: usize) -> u16 {
        if a == 0 || b == 0 {
            return 0;
        }
        FIELD.power(FIELD.log(a) + FIELD.log(b))
    }

    fn noise(len: usize, seed: u64) -> Vec<u8> {
        let mut x = seed | 1;
        (0..len)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 32) as u8
            })
            .collect()
    }

    /// Symbol `n` of a cell has one bit in each plane.
    fn symbol(cell: &[u8], n: usize) -> u16 {
        (0..16).fold(0, |sum, plane| {
            sum | u16::from(cell[plane * PLANE + n / 8] >> (n % 8) & 1) << plane
        })
    }

    fn encode(coder: &mut Coder, data: &[Vec<u8>], lost: &[usize]) {
        coder.start();
        for (i, piece) in data.iter().enumerate() {
            coder.push(if lost.contains(&i) { &[] } else { piece });
        }
        coder.finish();
    }

    #[test]
    fn field_and_basis_follow_their_definition() {
        let mut seen: Vec<u16> = FIELD.exp.clone();
        seen.sort_unstable();
        assert!(seen.iter().copied().eq(1..=u16::MAX));
        for i in 1..16 {
            let b = 1usize << i;
            assert_eq!(product(b, b) ^ b as u16, b as u16 >> 1);
        }
        for (a, b, c) in [(3, 77, 40_000), (65_535, 2, 9), (256, 511, 12_345)] {
            assert_eq!(product(a, b ^ c), product(a, b) ^ product(a, c));
            assert_eq!(
                product(product(a, b) as usize, c),
                product(a, product(b, c) as usize)
            );
        }
    }

    #[test]
    fn repair_pieces_match_the_written_formula() {
        for (count, repair) in [(1, 4), (4, 4), (21, 5), (150, 8)] {
            let data: Vec<_> = (0..count).map(|i| noise(2 * CELL, 90 + i as u64)).collect();
            let mut coder = Coder::new(repair, 2 * CELL);
            encode(&mut coder, &data, &[]);
            let rows = repair.next_power_of_two();
            let mut piece = vec![0; 2 * CELL];
            for j in 0..repair {
                coder.repair(j, &mut piece);
                for n in [0, 1, 1000, PLANE * 8 - 1] {
                    let expected = data.iter().enumerate().fold(0, |sum, (i, data)| {
                        let x = rows + i;
                        let log = FIELD.log(x / rows) + ORDER - FIELD.log(x ^ j);
                        sum ^ product(symbol(&data[CELL..], n).into(), FIELD.power(log).into())
                    });
                    assert_eq!(symbol(&piece[CELL..], n), expected);
                }
            }
        }
    }

    // Every loss of data and repair pieces up to the limit, in small groups.
    #[test]
    fn every_combination_of_losses_is_restored() -> Result<()> {
        for (count, repair) in [(1, 4), (3, 4), (6, 4), (9, 3)] {
            let data: Vec<_> = (0..count).map(|i| noise(CELL, 7 + i as u64)).collect();
            let mut coder = Coder::new(repair, CELL);
            encode(&mut coder, &data, &[]);
            let stored: Vec<Vec<u8>> = (0..repair)
                .map(|j| {
                    let mut piece = vec![0; CELL];
                    coder.repair(j, &mut piece);
                    piece
                })
                .collect();
            for mask in 0u32..1 << (count + repair) {
                if mask.count_ones() as usize > repair {
                    continue;
                }
                let lost: Vec<_> = (0..count).filter(|i| mask >> i & 1 != 0).collect();
                let left = (0..repair).filter(|j| mask >> (count + j) & 1 == 0);
                let from: Vec<_> = left.take(lost.len()).collect();
                encode(&mut coder, &data, &lost);
                for &j in &from {
                    coder.compare(j, &stored[j]);
                }
                coder.solve(&lost, &from, 0, &Job::default())?;
                let mut piece = vec![0; CELL];
                for (i, &n) in lost.iter().enumerate() {
                    coder.solved(i, &mut piece);
                    assert!(piece == data[n], "{count}+{repair} {mask:b}");
                }
            }
        }
        Ok(())
    }

    #[test]
    fn a_large_group_restores_its_full_limit() -> Result<()> {
        let (count, repair) = (1000, 130);
        let data: Vec<_> = (0..count).map(|i| noise(CELL, 3 + i as u64)).collect();
        let mut coder = Coder::new(repair, CELL);
        encode(&mut coder, &data, &[]);
        let mut stored = vec![vec![0; CELL]; repair];
        for (j, piece) in stored.iter_mut().enumerate() {
            coder.repair(j, piece);
        }
        let lost: Vec<_> = (0..repair).map(|i| i * 7 + i % 3).collect();
        let from: Vec<_> = (0..repair).collect();
        encode(&mut coder, &data, &lost);
        for &j in &from {
            coder.compare(j, &stored[j]);
        }
        coder.solve(&lost, &from, 0, &Job::default())?;
        let mut piece = vec![0; CELL];
        for (i, &n) in lost.iter().enumerate() {
            coder.solved(i, &mut piece);
            assert!(piece == data[n]);
        }
        Ok(())
    }
}
