//! Mixed-content frames. Gather text-like and binary chunks into two
//! contiguous streams so that unrelated data do not share a model.
use super::*;

const CHUNK: usize = 4096;
const HEADER: usize = 16;
const BROTLI: u8 = 14;

fn binary(map: &[u8], i: usize) -> bool {
    map[i / 8] & (1 << (i % 8)) != 0
}

pub(super) fn encode(raw: &[u8], limit: usize) -> Result<Option<Vec<u8>>> {
    if !(2 * CHUNK..=FRAME).contains(&raw.len()) {
        return Ok(None);
    }
    let mut map = vec![0; raw.len().div_ceil(CHUNK * 8)];
    let mut binary_len = 0;
    for (i, chunk) in raw.chunks(CHUNK).enumerate() {
        let unusual = chunk.iter().filter(|&&b| !(9..127).contains(&b)).count();
        if unusual > chunk.len() / 8 {
            map[i / 8] |= 1 << (i % 8);
            binary_len += chunk.len();
        }
    }
    let text_len = raw.len() - binary_len;
    let overhead = HEADER + map.len();
    if binary_len < CHUNK || text_len < CHUNK || limit <= overhead {
        return Ok(None);
    }
    let mut text = Vec::with_capacity(text_len);
    let mut bytes = Vec::with_capacity(binary_len);
    for (i, chunk) in raw.chunks(CHUNK).enumerate() {
        if binary(&map, i) {
            bytes.extend_from_slice(chunk);
        } else {
            text.extend_from_slice(chunk);
        }
    }
    let Some(block) = bsc::encode(&text, limit - overhead, &[1, 2])? else {
        return Ok(None);
    };
    let room = (limit - overhead - block.len()).min(bytes.len());
    if room == 0 {
        return Ok(None);
    }
    let mut packed = Vec::with_capacity(limit.min(raw.len()));
    packed.extend_from_slice(&(block.len() as u32).to_le_bytes());
    packed.extend_from_slice(&crc32fast::hash(&text).to_le_bytes());
    packed.extend_from_slice(&crc32fast::hash(&bytes).to_le_bytes());
    // Bind the chunk-map length and native block offset to the fingerprint.
    packed.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    packed.extend_from_slice(&map);
    packed.extend_from_slice(&block);
    drop(text);
    drop(block);
    let params = brotli::enc::BrotliEncoderParams {
        quality: 11,
        lgwin: 22,
        size_hint: binary_len,
        ..Default::default()
    };
    let start = packed.len();
    brotli::BrotliCompress(&mut bytes.as_slice(), &mut packed, &params)?;
    Ok((packed.len() - start <= room).then_some(packed))
}

pub(super) fn decode(data: &[u8], n: usize, crc: u32, trusted: &str) -> Result<Vec<u8>> {
    ensure!(
        (2 * CHUNK..=FRAME).contains(&n),
        "Invalid mixed frame length"
    );
    let chunks = n.div_ceil(CHUNK);
    let header = HEADER + chunks.div_ceil(8);
    ensure!(
        (header + 1..=n).contains(&data.len()),
        "Invalid mixed payload"
    );
    let id = bsc::fingerprint(data);
    ensure!(
        trusted.split(',').any(|key| key == id),
        "Missing mixed encoder fingerprint"
    );
    let block_len = u32::from_le_bytes(data[..4].try_into()?) as usize;
    let text_crc = u32::from_le_bytes(data[4..8].try_into()?);
    let binary_crc = u32::from_le_bytes(data[8..12].try_into()?);
    ensure!(
        u32::from_le_bytes(data[12..16].try_into()?) as usize == n,
        "Mixed length mismatch"
    );
    let map = &data[HEADER..header];
    ensure!(
        (chunks..map.len() * 8).all(|i| !binary(map, i)),
        "Nonzero chunk padding"
    );
    let binary_len: usize = (0..chunks)
        .filter(|&i| binary(map, i))
        .map(|i| (n - i * CHUNK).min(CHUNK))
        .sum();
    let text_len = n - binary_len;
    ensure!(
        text_len >= CHUNK && binary_len >= CHUNK,
        "Invalid stream lengths"
    );
    let (block, packed) = data[header..]
        .split_at_checked(block_len)
        .context("Invalid mixed block")?;
    ensure!(
        !packed.is_empty() && packed.len() <= binary_len,
        "Invalid binary stream"
    );
    // Only derive a subrecord fingerprint after authenticating the complete
    // locally generated payload including its lengths, CRCs and chunk map.
    let text = bsc::decode(BSC, block, text_len, text_crc, &bsc::fingerprint(block))?;
    let bytes = v7_lab::decode(BROTLI, packed.to_vec(), binary_len, binary_crc)?;
    let mut result = Vec::with_capacity(n);
    let (mut a, mut b) = (text.as_slice(), bytes.as_slice());
    for i in 0..chunks {
        let stream = if binary(map, i) { &mut b } else { &mut a };
        let size = (n - i * CHUNK).min(CHUNK);
        result.extend_from_slice(stream.split_off(..size).context("Short mixed stream")?);
    }
    ensure!(
        a.is_empty() && b.is_empty() && crc32fast::hash(&result) == crc,
        "Mixed checksum mismatch"
    );
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_round_trip_checks_map_budget_and_fingerprints() -> Result<()> {
        let mut raw = Vec::new();
        for i in 0..10 {
            raw.extend_from_slice(&vec![if i % 2 == 0 { 0 } else { b'a' }; CHUNK]);
        }
        raw.extend_from_slice(b"short tail");
        let n = raw.len();
        let crc = crc32fast::hash(&raw);
        let data = encode(&raw, n)?.context("Expected mixed block")?;
        let trust = bsc::fingerprint(&data);
        assert_eq!(decode(&data, n, crc, &trust)?, raw);
        assert!(encode(&raw, data.len() - 1)?.is_none());
        assert!(encode(&raw[..CHUNK], n)?.is_none());
        assert!(encode(&vec![0; n], n)?.is_none());
        assert!(decode(&data, n, crc, "").is_err());
        assert!(decode(&data, n, crc ^ 1, &trust).is_err());
        assert!(decode(&data, n + CHUNK * 8, crc, &trust).is_err());
        for index in [3, 4, 8, 12, HEADER + 1] {
            let mut bad = data.clone();
            bad[index] ^= 128;
            assert!(decode(&bad, n, crc, &trust).is_err());
            assert!(decode(&bad, n, crc, &bsc::fingerprint(&bad)).is_err());
        }
        Ok(())
    }
}
