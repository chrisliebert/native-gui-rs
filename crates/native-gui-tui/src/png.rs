//! Minimal PNG encoder for settled TUI frames (B-1188).
//!
//! The TUI crate stays dependency-free, so this module writes the same tiny
//! PNG subset the gallery needs in-house:
//!
//! * RGBA8 (`color type 6`, bit depth 8), non-interlaced;
//! * a zlib stream made of **stored** (uncompressed) deflate blocks, which
//!   every PNG decoder accepts;
//! * IEEE CRC32 per chunk and Adler-32 for the zlib stream;
//! * one filter byte (`0`, None) at the start of every scanline.
//!
//! There is no palette, interlace, gamma or ancillary chunk. The output is a
//! valid PNG, not a memory-optimal one: a full 80x24 frame is roughly 1 MiB,
//! which is negligible for screenshot capture and keeps the encoder auditable.

use native_gui_core::error::{GuiError, GuiResult};

/// The eight-byte PNG signature.
pub const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

const COLOR_TYPE_RGBA: u8 = 6;
const BIT_DEPTH: u8 = 8;
const MAX_STORED_BLOCK: usize = 65_535;

/// Encodes a top-down RGBA8 buffer as a complete PNG file.
///
/// `rgba` must be exactly `width * height * 4` bytes. Zero-sized images are
/// refused: the capture contract requires positive dimensions.
pub fn encode_rgba(width: u32, height: u32, rgba: &[u8]) -> GuiResult<Vec<u8>> {
    if width == 0 || height == 0 {
        return Err(GuiError::Backend(
            "tui.png: width and height must be positive".to_owned(),
        ));
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| GuiError::Backend("tui.png: image dimensions overflow".to_owned()))?;
    if rgba.len() != expected {
        return Err(GuiError::Backend(format!(
            "tui.png: expected {expected} RGBA bytes for {width}x{height}, got {}",
            rgba.len()
        )));
    }

    // Filter byte 0 (None) + one RGBA scanline per row.
    let stride = (width as usize) * 4;
    let mut raw = Vec::with_capacity((height as usize) * (stride + 1));
    for row in 0..height as usize {
        raw.push(0);
        let start = row * stride;
        raw.extend_from_slice(&rgba[start..start + stride]);
    }

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(BIT_DEPTH);
    ihdr.push(COLOR_TYPE_RGBA);
    ihdr.push(0); // compression method: deflate
    ihdr.push(0); // filter method: adaptive (only filter 0 written)
    ihdr.push(0); // interlace: none

    let mut out = Vec::with_capacity(8 + 25 + raw.len() + 1024);
    out.extend_from_slice(&PNG_SIGNATURE);
    write_chunk(&mut out, b"IHDR", &ihdr);
    write_chunk(&mut out, b"IDAT", &zlib_stored(&raw));
    write_chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

/// Writes one length/type/data/CRC chunk.
fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);

    let mut crc = Crc32::new();
    crc.update(kind);
    crc.update(data);
    out.extend_from_slice(&crc.finish().to_be_bytes());
}

/// Wraps `raw` in a zlib stream made of stored deflate blocks.
fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    // CMF/FLG: deflate, 32 KiB window, no dictionary, fastest compression
    // level; 0x7801 is divisible by 31 as the format requires.
    let mut zlib = Vec::with_capacity(raw.len() + (raw.len() / MAX_STORED_BLOCK + 1) * 5 + 8);
    zlib.push(0x78);
    zlib.push(0x01);

    let mut offset = 0;
    while offset < raw.len() {
        let len = (raw.len() - offset).min(MAX_STORED_BLOCK);
        let final_block = offset + len == raw.len();
        zlib.push(if final_block { 1 } else { 0 });
        zlib.extend_from_slice(&(len as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(len as u16)).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + len]);
        offset += len;
    }

    zlib.extend_from_slice(&adler32(raw).to_be_bytes());
    zlib
}

/// Incremental IEEE CRC-32 (the polynomial PNG specifies).
struct Crc32(u32);

impl Crc32 {
    fn new() -> Self {
        Self(0xFFFF_FFFF)
    }

    fn update(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= byte as u32;
            for _ in 0..8 {
                let mask = (self.0 & 1).wrapping_neg();
                self.0 = (self.0 >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
    }

    fn finish(self) -> u32 {
        !self.0
    }
}

/// zlib's Adler-32 checksum.
fn adler32(bytes: &[u8]) -> u32 {
    const MOD: u32 = 65_521;
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in bytes {
        a += byte as u32;
        if a >= MOD {
            a -= MOD;
        }
        b += a;
        b %= MOD;
    }
    (b << 16) | a
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads one chunk starting at `offset`; returns `(kind, data, next)`.
    fn chunk_at(bytes: &[u8], offset: usize) -> (&[u8], &[u8], usize) {
        let len = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        let kind = &bytes[offset + 4..offset + 8];
        let data = &bytes[offset + 8..offset + 8 + len];
        let crc_offset = offset + 8 + len;
        let stored = u32::from_be_bytes(bytes[crc_offset..crc_offset + 4].try_into().unwrap());
        let mut crc = Crc32::new();
        crc.update(kind);
        crc.update(data);
        assert_eq!(stored, crc.finish(), "chunk CRC must be valid");
        (kind, data, crc_offset + 4)
    }

    /// Decodes a zlib stream containing only stored blocks.
    fn inflate_stored(zlib: &[u8]) -> Vec<u8> {
        assert_eq!(&zlib[..2], &[0x78, 0x01], "zlib header");
        let mut out = Vec::new();
        let mut offset = 2;
        loop {
            let header = zlib[offset];
            offset += 1;
            assert_eq!(header & 0b110, 0, "stored block only");
            let len = u16::from_le_bytes(zlib[offset..offset + 2].try_into().unwrap()) as usize;
            let nlen = u16::from_le_bytes(zlib[offset + 2..offset + 4].try_into().unwrap());
            assert_eq!(nlen, !(len as u16), "NLEN is the one's complement of LEN");
            offset += 4;
            out.extend_from_slice(&zlib[offset..offset + len]);
            offset += len;
            if header & 1 == 1 {
                break;
            }
        }
        let stored = u32::from_be_bytes(zlib[offset..offset + 4].try_into().unwrap());
        assert_eq!(stored, adler32(&out), "Adler-32 must match the raw data");
        out
    }

    #[test]
    fn crc_and_adler_match_known_vectors() {
        let mut crc = Crc32::new();
        crc.update(b"123456789");
        assert_eq!(crc.finish(), 0xCBF4_3926);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn encodes_a_valid_single_pixel_rgba_png() {
        let png = encode_rgba(1, 1, &[255, 0, 0, 255]).expect("encode");
        assert_eq!(&png[..8], &PNG_SIGNATURE);

        let (kind, ihdr, next) = chunk_at(&png, 8);
        assert_eq!(kind, b"IHDR");
        assert_eq!(u32::from_be_bytes(ihdr[..4].try_into().unwrap()), 1);
        assert_eq!(u32::from_be_bytes(ihdr[4..8].try_into().unwrap()), 1);
        assert_eq!(ihdr[8], BIT_DEPTH);
        assert_eq!(ihdr[9], COLOR_TYPE_RGBA);
        assert_eq!(&ihdr[10..], &[0, 0, 0]);

        let (kind, idat, next) = chunk_at(&png, next);
        assert_eq!(kind, b"IDAT");
        assert_eq!(
            inflate_stored(idat),
            vec![0, 255, 0, 0, 255],
            "filter byte then straight-alpha RGBA"
        );

        let (kind, iend, end) = chunk_at(&png, next);
        assert_eq!(kind, b"IEND");
        assert!(iend.is_empty());
        assert_eq!(end, png.len(), "no trailing bytes");
    }

    #[test]
    fn encodes_multiple_rows_and_stored_block_boundaries() {
        // 200x200 RGBA is 160 800 raw bytes plus filters, crossing the 65 535
        // byte stored-block boundary twice.
        let pixels = vec![7u8; 200 * 200 * 4];
        let png = encode_rgba(200, 200, &pixels).expect("encode");
        let (_, ihdr, next) = chunk_at(&png, 8);
        assert_eq!(u32::from_be_bytes(ihdr[..4].try_into().unwrap()), 200);
        assert_eq!(u32::from_be_bytes(ihdr[4..8].try_into().unwrap()), 200);
        let (kind, idat, _) = chunk_at(&png, next);
        assert_eq!(kind, b"IDAT");
        let raw = inflate_stored(idat);
        assert_eq!(raw.len(), 200 * (1 + 200 * 4));
        assert_eq!(raw[0], 0, "first scanline filter");
        assert_eq!(raw[1 + 200 * 4], 0, "second scanline filter");
        assert!(raw[1..].iter().all(|byte| *byte == 7 || *byte == 0));
    }

    #[test]
    fn refuses_wrong_buffer_lengths_and_zero_dimensions() {
        assert!(encode_rgba(0, 1, &[]).is_err());
        assert!(encode_rgba(1, 0, &[]).is_err());
        assert!(encode_rgba(2, 2, &[0; 15]).is_err());
    }
}
