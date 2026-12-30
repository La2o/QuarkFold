//! Writes bits from the lowest to the highest, as Deflate wants them.

#[derive(Default)]
pub struct BitWriter {
    waiting: u64,
    count: u32,
}

impl BitWriter {
    /// Add the low `count` bits of a value that has no higher ones. At most
    /// 56 bits fit between two calls of `flush`.
    #[inline(always)]
    pub fn put(&mut self, value: u64, count: u32) {
        debug_assert!(self.count + count < 64 && value >> count == 0);
        self.waiting |= value << self.count;
        self.count += count;
    }

    /// Move whole bytes to `out[*at..]`, which needs room for eight.
    #[inline(always)]
    pub fn flush(&mut self, out: &mut [u8], at: &mut usize) {
        out[*at..*at + 8].copy_from_slice(&self.waiting.to_le_bytes());
        let bytes = self.count / 8;
        *at += bytes as usize;
        self.waiting >>= bytes * 8;
        self.count &= 7;
    }

    /// Fill the last byte with zeros and append it.
    pub fn align(&mut self, out: &mut Vec<u8>) {
        let bytes = self.count.div_ceil(8) as usize;
        out.extend_from_slice(&self.waiting.to_le_bytes()[..bytes]);
        *self = Self::default();
    }
}
