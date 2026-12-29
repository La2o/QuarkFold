//! LZ4 files with several frames. The crate reads one frame at a time. A frame
//! of the old format must be the last one.
use super::*;
use io::BufRead;
use lz4_flex::frame::FrameDecoder;

const FRAME: u32 = 0x184d2204;
const OLD_FRAME: u32 = 0x184c2102;

/// The input of one frame, whose first bytes were already read.
struct Frame<R> {
    start: io::Cursor<[u8; 4]>,
    input: R,
    old: bool,
    /// The crate returns no data at the end of the input, at the end mark and
    /// for a block without content. These two tell the cases apart.
    ended: bool,
    marked: bool,
}

impl<R: Read> Read for Frame<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut n = self.start.read(buf)?;
        if n > 0 {
            return Ok(n);
        }
        // The crate asks for the size of a block with one call. Fill the
        // buffer, so that the size arrives in one piece.
        while n < buf.len() {
            match self.input.read(&mut buf[n..]) {
                Ok(0) => {
                    self.ended = true;
                    break;
                }
                Ok(more) => n += more,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        if let Ok(size) = <[u8; 4]>::try_from(&buf[..n]) {
            let size = u32::from_le_bytes(size);
            self.marked |= size == 0;
            // The crate would take the start of another frame for a size.
            if self.old && matches!(size, FRAME | OLD_FRAME | 0x184d2a50..=0x184d2a5f) {
                return Err(io::Error::other("Unsupported LZ4 frame after an old one"));
            }
        }
        Ok(n)
    }
}

pub(super) struct Frames<R: Read> {
    /// Reads the current frame and owns the input meanwhile.
    decoder: Option<FrameDecoder<Frame<R>>>,
    input: Option<R>,
    first: bool,
}

impl<R: BufRead> Frames<R> {
    pub(super) fn new(input: R) -> Self {
        Self {
            decoder: None,
            input: Some(input),
            first: true,
        }
    }

    /// Go to the next frame that holds data, or to the end of the input.
    fn next(&mut self) -> io::Result<()> {
        while let Some(input) = &mut self.input {
            if input.fill_buf()?.is_empty() {
                break;
            }
            let mut start = Vec::with_capacity(4);
            input.take(4).read_to_end(&mut start)?;
            start.resize(4, 0);
            let magic = [start[0], start[1], start[2], start[3]];
            match u32::from_le_bytes(magic) {
                0x184d2a50..=0x184d2a5f => {
                    let incomplete = || io::Error::other("Incomplete skippable LZ4 frame");
                    let mut size = [0; 4];
                    input.read_exact(&mut size).map_err(|e| match e.kind() {
                        io::ErrorKind::UnexpectedEof => incomplete(),
                        _ => e,
                    })?;
                    let size = u64::from(u32::from_le_bytes(size));
                    if io::copy(&mut input.take(size), &mut io::sink())? != size {
                        return Err(incomplete());
                    }
                }
                // The crate explains what is wrong with the first frame.
                kind if self.first || matches!(kind, FRAME | OLD_FRAME) => {
                    self.first = false;
                    self.decoder = self.input.take().map(|input| {
                        FrameDecoder::new(Frame {
                            start: io::Cursor::new(magic),
                            input,
                            old: kind == OLD_FRAME,
                            ended: false,
                            marked: false,
                        })
                    });
                }
                _ => return Err(io::Error::other("Unexpected data after an LZ4 frame")),
            }
        }
        Ok(())
    }
}

impl<R: BufRead> Read for Frames<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            let Some(decoder) = &mut self.decoder else {
                self.next()?;
                if self.decoder.is_none() {
                    return Ok(0);
                }
                continue;
            };
            let n = decoder.read(buf)?;
            let frame = decoder.get_mut();
            let marked = std::mem::take(&mut frame.marked);
            if n > 0 {
                return Ok(n);
            }
            // An old frame can end without a mark.
            if frame.ended && !frame.old {
                return Err(io::Error::other("Incomplete LZ4 frame"));
            }
            if frame.ended || marked {
                self.input = self
                    .decoder
                    .take()
                    .map(|decoder| decoder.into_inner().input);
            }
        }
    }
}
