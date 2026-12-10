//! A picture's size in pixels from the start of its file (PNG, JPEG, GIF, WebP, BMP), for the
//! `"read": "images"` source: no decoding, at most 512 KB read (a JPEG's size can come after
//! its metadata).

use std::io::Read;

/// The width and height of the picture at `path`, if its format is one of those known.
pub fn size_of(path: &std::path::Path) -> Option<(u32, u32)> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut b = Vec::new();
    f.by_ref().take(512 * 1024).read_to_end(&mut b).ok()?;
    size(&b)
}

/// The size from a picture's first bytes.
pub fn size(b: &[u8]) -> Option<(u32, u32)> {
    let be16 = |i: usize| b.get(i..i + 2).map(|s| u16::from_be_bytes([s[0], s[1]]) as u32);
    let le16 = |i: usize| b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as u32);
    let be32 = |i: usize| b.get(i..i + 4).map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]));
    let le32 = |i: usize| b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some((be32(16)?, be32(20)?));
    }
    if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        return Some((le16(6)?, le16(8)?));
    }
    if b.starts_with(b"BM") {
        let h = le32(22)? as i32;
        return Some((le32(18)?, h.unsigned_abs()));
    }
    if b.len() > 30 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        return match &b[12..16] {
            b"VP8X" => Some(((le32(24)? & 0xff_ffff) + 1, (le32(27)? & 0xff_ffff) + 1)),
            b"VP8 " => Some((le16(26)? & 0x3fff, le16(28)? & 0x3fff)),
            b"VP8L" => {
                let v = le32(21)?;
                Some(((v & 0x3fff) + 1, ((v >> 14) & 0x3fff) + 1))
            }
            _ => None,
        };
    }
    if b.starts_with(&[0xff, 0xd8]) {
        // the markers after the start, each with its length, until a frame's start (SOFn)
        let mut i = 2;
        while i + 9 < b.len() {
            if b[i] != 0xff {
                i += 1;
                continue;
            }
            let m = b[i + 1];
            if m == 0xff {
                i += 1;
                continue;
            }
            if matches!(m, 0xd8 | 0x01 | 0xd0..=0xd7) {
                i += 2;
                continue;
            }
            if matches!(m, 0xc0..=0xcf) && !matches!(m, 0xc4 | 0xc8 | 0xcc) {
                return Some((be16(i + 7)?, be16(i + 5)?));
            }
            i += 2 + be16(i + 2)? as usize;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::size;

    #[test]
    fn reads_the_known_headers() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend([0, 0, 0x0b, 0xb8, 0, 0, 0x07, 0xd0]);
        assert_eq!(size(&png), Some((3000, 2000)));
        assert_eq!(size(b"GIF89a\x10\x00\x20\x00rest"), Some((16, 32)));
        // a JPEG: start, an APP0 of 16 bytes, then a baseline frame 480 high, 640 wide
        let mut jpg = vec![0xff, 0xd8, 0xff, 0xe0, 0, 16];
        jpg.extend([0u8; 14]);
        jpg.extend([0xff, 0xc0, 0, 17, 8, 0x01, 0xe0, 0x02, 0x80, 3]);
        jpg.extend([0u8; 12]);
        assert_eq!(size(&jpg), Some((640, 480)));
        assert_eq!(size(b"not a picture at all, just words"), None);
        // cut short: no size, no panic
        assert_eq!(size(&jpg[..12]), None);
    }
}
