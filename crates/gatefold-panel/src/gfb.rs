//! The `.gfb` frame file: one [`IndexedFrame`] with the panel profile that it
//! was made for.
//!
//! ```text
//! offset  size  field
//! 0       4     magic "GFB1"
//! 4       2     width, little-endian
//! 6       2     height, little-endian
//! 8       8     palette hash of the profile (PanelProfile::palette_hash)
//! 16      1     length N of the profile id
//! 17      N     profile id, UTF-8
//! 17+N    ...   pixels: two per byte, first pixel in the high nibble, row by row
//! ```
//!
//! If the profile id or the palette hash is not the current one, the frame is
//! stale: Gatefold processes the photo again from its original.

use crate::{IndexedFrame, PanelProfile};

const MAGIC: &[u8; 4] = b"GFB1";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum GfbError {
    #[error("not a Gatefold frame file")]
    BadMagic,
    #[error("the frame file is shorter than its header says")]
    Truncated,
    #[error("the frame file contains a colour code that is not valid: {0}")]
    BadCode(u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GfbHeader {
    pub width: u32,
    pub height: u32,
    pub palette_hash: u64,
    pub profile_id: String,
}

impl GfbHeader {
    /// True if the frame was made for this profile and its current palette.
    pub fn matches(&self, profile: &PanelProfile) -> bool {
        self.profile_id == profile.id
            && self.palette_hash == profile.palette_hash()
            && (self.width, self.height) == (profile.width, profile.height)
    }
}

pub fn encode(frame: &IndexedFrame, profile: &PanelProfile) -> Vec<u8> {
    let id = profile.id.as_bytes();
    assert!(id.len() <= u8::MAX as usize, "profile id too long");
    let pixels = frame.pixels();
    let mut out = Vec::with_capacity(17 + id.len() + pixels.len().div_ceil(2));
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(frame.width() as u16).to_le_bytes());
    out.extend_from_slice(&(frame.height() as u16).to_le_bytes());
    out.extend_from_slice(&profile.palette_hash().to_le_bytes());
    out.push(id.len() as u8);
    out.extend_from_slice(id);
    for pair in pixels.chunks(2) {
        let lo = pair.get(1).copied().unwrap_or(0);
        out.push((pair[0] << 4) | lo);
    }
    out
}

pub fn decode(bytes: &[u8]) -> Result<(GfbHeader, IndexedFrame), GfbError> {
    let header = read_header(bytes)?;
    let start = 17 + header.profile_id.len();
    let n = header.width as usize * header.height as usize;
    let data = bytes
        .get(start..start + n.div_ceil(2))
        .ok_or(GfbError::Truncated)?;
    let mut pixels = Vec::with_capacity(n);
    for &b in data {
        pixels.push(b >> 4);
        pixels.push(b & 0x0f);
    }
    pixels.truncate(n);
    let frame =
        IndexedFrame::from_codes(header.width, header.height, pixels).ok_or(GfbError::Truncated)?;
    if let Some(code) = frame.first_invalid_code() {
        return Err(GfbError::BadCode(code));
    }
    Ok((header, frame))
}

/// Read only the header, to check whether a frame is stale.
pub fn read_header(bytes: &[u8]) -> Result<GfbHeader, GfbError> {
    if bytes.get(..4) != Some(MAGIC) {
        return Err(GfbError::BadMagic);
    }
    let fixed = bytes.get(4..17).ok_or(GfbError::Truncated)?;
    let width = u16::from_le_bytes([fixed[0], fixed[1]]) as u32;
    let height = u16::from_le_bytes([fixed[2], fixed[3]]) as u32;
    let palette_hash = u64::from_le_bytes(fixed[4..12].try_into().expect("8 bytes"));
    let id_len = fixed[12] as usize;
    let id = bytes.get(17..17 + id_len).ok_or(GfbError::Truncated)?;
    Ok(GfbHeader {
        width,
        height,
        palette_hash,
        profile_id: String::from_utf8_lossy(id).into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let profile = PanelProfile::inky_impression_13();
        let frame =
            IndexedFrame::reference_pattern(profile.width, profile.height, &profile.colours());
        let bytes = encode(&frame, &profile);
        assert_eq!(bytes.len(), 17 + profile.id.len() + 1600 * 1200 / 2);
        let (header, back) = decode(&bytes).unwrap();
        assert!(header.matches(&profile));
        assert_eq!(back, frame);
    }

    #[test]
    fn odd_pixel_count() {
        let profile = PanelProfile::inky_impression_13();
        let frame = IndexedFrame::filled(3, 3, crate::Colour::Red);
        let (_, back) = decode(&encode(&frame, &profile)).unwrap();
        assert_eq!(back, frame);
    }

    #[test]
    fn rejects_bad_files() {
        assert_eq!(decode(b"nope").unwrap_err(), GfbError::BadMagic);
        let profile = PanelProfile::inky_impression_13();
        let frame = IndexedFrame::filled(4, 4, crate::Colour::Red);
        let bytes = encode(&frame, &profile);
        assert_eq!(
            decode(&bytes[..bytes.len() - 1]).unwrap_err(),
            GfbError::Truncated
        );
        let mut bad = bytes.clone();
        *bad.last_mut().unwrap() = 0x77;
        assert_eq!(decode(&bad).unwrap_err(), GfbError::BadCode(7));
    }

    #[test]
    fn palette_change_makes_frames_stale() {
        let mut profile = PanelProfile::inky_impression_13();
        let header = read_header(&encode(
            &IndexedFrame::filled(1600, 1200, crate::Colour::White),
            &profile,
        ))
        .unwrap();
        profile.palette[1].rgb = [255, 255, 255];
        assert!(!header.matches(&profile));
    }
}
