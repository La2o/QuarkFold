#![doc = include_str!("../README.md")]
mod bits;
mod blocks;
mod decode;
mod huffman;
mod lazy;
mod matches;
mod optimal;
mod split;
mod symbols;
#[cfg(test)]
mod tests;

pub use decode::{Decoder, Invalid, Status};
pub use symbols::WINDOW;

/// Compresses data to Deflate.
///
/// The output depends only on the level and the input, not on what the encoder
/// did before, the processor or the number of threads.
pub struct Encoder {
    way: Way,
}

enum Way {
    Lazy(Box<lazy::Lazy>, lazy::Params),
    Optimal(Box<optimal::Optimal>, optimal::Params),
}

impl Encoder {
    /// Levels go from 1, the fastest, to 9, the smallest. Others count as the
    /// nearest of these.
    pub fn new(level: u32) -> Self {
        let lazy =
            |depth, nice, ahead| Way::Lazy(Default::default(), lazy::Params { depth, nice, ahead });
        let optimal = |depth, nice, step, passes, thorough| {
            Way::Optimal(
                Default::default(),
                optimal::Params {
                    depth,
                    nice,
                    step,
                    passes,
                    thorough,
                },
            )
        };
        let way = match level {
            0..=1 => lazy(8, 16, 1),
            2 => lazy(16, 30, 1),
            3 => lazy(35, 65, 2),
            4 => optimal(8, 24, 250, 0, true),
            5 => optimal(10, 32, 150, 1, false),
            6 => optimal(16, 32, 120, 1, false),
            7 => optimal(30, 64, 120, 2, false),
            8 => optimal(60, 128, 100, 3, true),
            _ => optimal(100, 258, 100, 6, true),
        };
        Self { way }
    }

    /// Append data[start..] to `out` as Deflate. The bytes before are history:
    /// the decoder has them already, and matches may reach back into them.
    ///
    /// Without `last` the output ends at the start of a byte and more must
    /// follow, for example the next piece from another encoder.
    ///
    /// # Panics
    ///
    /// If `start` is greater than the length of `data`.
    pub fn compress(&mut self, data: &[u8], start: usize, last: bool, out: &mut Vec<u8>) {
        self.compress_while(data, start, last, out, &mut || true);
    }

    /// The same, but ask `go_on` again and again, at least every 400 KB. Once
    /// it says no, return false and leave an incomplete output.
    ///
    /// # Panics
    ///
    /// If `start` is greater than the length of `data`.
    pub fn compress_while(
        &mut self,
        data: &[u8],
        start: usize,
        last: bool,
        out: &mut Vec<u8>,
        go_on: &mut dyn FnMut() -> bool,
    ) -> bool {
        let history = start.min(WINDOW);
        let data = &data[start - history..];
        let mut blocks = blocks::Blocks::new(out);
        if data.len() == history && last {
            blocks.add(&[], &symbols::Counts::default(), &[], true);
        }
        let add = |symbols: &[_], counts: &_, raw: &[u8], end| {
            blocks.add(symbols, counts, raw, end && last)
        };
        let complete = match &mut self.way {
            Way::Lazy(lazy, params) => lazy.run(data, history, *params, go_on, add),
            Way::Optimal(optimal, params) => optimal.run(data, history, *params, go_on, add),
        };
        if last {
            blocks.finish()
        } else {
            blocks.finish_piece()
        }
        complete
    }
}
