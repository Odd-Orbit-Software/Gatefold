//! A panel that writes each frame to a PNG file, in the profile's palette.

use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::{IndexedFrame, Panel, PanelError, PanelProfile, RefreshSpeed, RefreshStats};

pub struct Simulator {
    profile: PanelProfile,
    output: PathBuf,
    /// Sleep for the profile's expected refresh time (warm or cold), so
    /// timing logic behaves as on hardware.
    pub realistic_timing: bool,
    last_finished: Option<Instant>,
}

impl Simulator {
    pub fn new(profile: PanelProfile, output: impl Into<PathBuf>) -> Self {
        Self {
            profile,
            output: output.into(),
            realistic_timing: false,
            last_finished: None,
        }
    }

    /// Convert a frame to RGB8 with the profile's palette.
    pub fn to_rgb(profile: &PanelProfile, frame: &IndexedFrame) -> Result<Vec<u8>, PanelError> {
        let mut lut = [[255u8, 0, 255]; 16];
        for e in &profile.palette {
            lut[e.colour.code() as usize] = e.rgb;
        }
        let mut rgb = Vec::with_capacity(frame.pixels().len() * 3);
        for &code in frame.pixels() {
            if code as usize >= lut.len() || profile.rgb(code).is_none() {
                return Err(PanelError::BadColour(code));
            }
            rgb.extend_from_slice(&lut[code as usize]);
        }
        Ok(rgb)
    }
}

impl Panel for Simulator {
    fn profile(&self) -> &PanelProfile {
        &self.profile
    }

    fn show(
        &mut self,
        frame: &IndexedFrame,
        speed: RefreshSpeed,
    ) -> Result<RefreshStats, PanelError> {
        let start = Instant::now();
        let rgb = Self::to_rgb(&self.profile, frame)?;
        let tmp = self.output.with_extension("png.tmp");
        {
            let file = BufWriter::new(File::create(&tmp)?);
            let mut enc = png::Encoder::new(file, frame.width(), frame.height());
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc
                .write_header()
                .map_err(|e| PanelError::Png(e.to_string()))?;
            w.write_image_data(&rgb)
                .map_err(|e| PanelError::Png(e.to_string()))?;
        }
        std::fs::rename(&tmp, &self.output)?;
        let refresh = if self.realistic_timing {
            let idle = self.last_finished.map(|t| t.elapsed());
            let d = self.profile.expected_refresh(speed, idle);
            std::thread::sleep(d);
            d
        } else {
            Duration::ZERO
        };
        self.last_finished = Some(Instant::now());
        Ok(RefreshStats {
            refresh,
            total: start.elapsed(),
            ..Default::default()
        })
    }
}
