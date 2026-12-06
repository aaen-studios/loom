//! An agent's computer screen as H.264 (docs/computers.md, "Frames as the browser's";
//! LOO-805): the window's decoder, Cisco's OpenH264, which keeps what it has decoded from
//! one access unit to the next, so each unit goes through it once, in order.

use std::sync::{Arc, Mutex};

use openh264::decoder::{DecodedYUV, Decoder};
use openh264::formats::YUVSource;

/// The decoder for the watched screen's cast, shared with the background task that
/// decodes, one batch at a time. A new one starts fresh, at a key frame.
#[derive(Clone, Default)]
pub struct ScreenVideo(Arc<Mutex<Option<Decoder>>>);

impl ScreenVideo {
    /// Decodes `units`, access units in order, giving the newest picture they make as
    /// BGRA, or none when none made one. An error is a stream that can't be decoded
    /// from here on, for the window to ask for it again from a key frame.
    pub fn decode(&self, units: &[Vec<u8>]) -> Result<Option<image::RgbaImage>, ()> {
        let mut held = self.0.lock().map_err(|_| ())?;
        if held.is_none() {
            *held = Some(Decoder::new().map_err(|_| ())?);
        }
        let decoder = held.as_mut().ok_or(())?;
        let mut newest = None;
        for unit in units {
            match decoder.decode(unit) {
                Ok(Some(yuv)) => newest = bgra_of(&yuv),
                Ok(None) => {}
                Err(_) => {
                    *held = None;
                    return Err(());
                }
            }
        }
        Ok(newest)
    }
}

/// A decoded picture as GPUI draws one: BGRA.
fn bgra_of(yuv: &DecodedYUV<'_>) -> Option<image::RgbaImage> {
    let (w, h) = yuv.dimensions();
    let mut pixels = vec![0u8; w * h * 4];
    yuv.write_rgba8(&mut pixels);
    for px in pixels.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    image::RgbaImage::from_raw(u32::try_from(w).ok()?, u32::try_from(h).ok()?, pixels)
}

#[cfg(test)]
mod tests {
    use super::ScreenVideo;
    use openh264::encoder::Encoder;
    use openh264::formats::{RgbSliceU8, YUVBuffer};

    /// A screen `w` × `h` of one colour, encoded as an access unit.
    fn unit(encoder: &mut Encoder, w: usize, h: usize, rgb: [u8; 3]) -> Vec<u8> {
        let pixels: Vec<u8> = (0..w * h).flat_map(|_| rgb).collect();
        let yuv = YUVBuffer::from_rgb_source(RgbSliceU8::new(&pixels, (w, h)));
        encoder.encode(&yuv).unwrap().to_vec()
    }

    #[test]
    fn a_cast_decodes_an_access_unit_at_a_time() {
        let mut encoder = Encoder::new().unwrap();
        let first = unit(&mut encoder, 64, 48, [200, 40, 40]);
        let second = unit(&mut encoder, 64, 48, [40, 40, 200]);
        let video = ScreenVideo::default();
        let red = video.decode(&[first]).unwrap().expect("a picture");
        assert_eq!((red.width(), red.height()), (64, 48));
        // BGRA: red is in the third byte.
        let px = red.get_pixel(32, 24).0;
        assert!(px[2] > 150 && px[0] < 100, "{px:?}");
        let blue = video.decode(&[second]).unwrap().expect("the next");
        let px = blue.get_pixel(32, 24).0;
        assert!(px[0] > 150 && px[2] < 100, "{px:?}");
        // Without a key frame first, a new decoder has nothing to show.
        assert!(ScreenVideo::default().decode(&[]).unwrap().is_none());
    }
}
