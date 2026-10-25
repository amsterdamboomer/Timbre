//! Decoded video frame passed from the reader thread to the UI.

/// Tolerance when comparing frame PTS against the clock (half a frame at
/// 24 fps is ~20 ms; 30 ms covers common rates without double-displaying).
pub const FRAME_EPS: f64 = 0.030;

#[derive(Debug, Clone)]
pub struct Frame {
    /// Presentation timestamp in media time (seconds).
    pub pts: f64,
    /// Session id at decode time; frames from a superseded seek are dropped.
    pub session: u64,
    /// RGBA pixels, `w * h * 4` bytes.
    pub rgba: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

impl Frame {
    pub fn as_color_image(&self) -> egui_color_image::RawImage {
        egui_color_image::RawImage::from_rgba(self.w, self.h, &self.rgba)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_image_copies_pixels() {
        let f = Frame {
            pts: 1.0,
            session: 1,
            rgba: vec![1, 2, 3, 4],
            w: 1,
            h: 1,
        };
        let img = f.as_color_image();
        assert_eq!(img.rgba, vec![1, 2, 3, 4]);
    }
}

/// Minimal bridge so this crate stays UI-agnostic (egui types are converted
/// by the app). Kept tiny on purpose.
pub mod egui_color_image {
    pub struct RawImage {
        pub w: u32,
        pub h: u32,
        pub rgba: Vec<u8>,
    }

    impl RawImage {
        pub fn from_rgba(w: u32, h: u32, rgba: &[u8]) -> Self {
            Self {
                w,
                h,
                rgba: rgba.to_vec(),
            }
        }
    }
}
