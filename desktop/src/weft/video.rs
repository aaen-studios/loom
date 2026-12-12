//! A video's pictures for a view's player (docs/weft-spec.md, "Audio and video"),
//! decoded off the UI thread by the system's own decoder, Media Foundation on Windows
//! and AVFoundation on a Mac, as BGRA frames at most `WIDE` pixels wide, a few ahead of
//! where the video is. Its sound plays through the view's mixer (`audio`), whose clock
//! says which frame shows. Where there's no decoder, a video shows its poster.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Whether this system has a decoder for a video's pictures: Media Foundation on
/// Windows, AVFoundation on a Mac. Elsewhere a view's video shows its poster, and one in
/// the chat is a file (docs/chat.md, "Videos").
pub const DECODES: bool = cfg!(any(windows, target_os = "macos"));

/// The widest a video's frames are decoded: a view is at most about 700 points wide,
/// at twice that on a sharp screen.
pub const WIDE: u32 = 1280;
/// How many frames are decoded ahead of the one shown.
const AHEAD: usize = 5;

/// One picture of a video: BGRA, `w` × `h`, and when it shows, in seconds from the
/// file's start, counting on through each time the video comes round (`Clip::lap`).
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
    pub at: f64,
}

/// A video being decoded for a player.
#[derive(Default)]
pub struct Clip {
    frames: Mutex<VecDeque<Frame>>,
    seek: Mutex<Option<f64>>,
    /// Its length in seconds, once it's open.
    secs: Mutex<Option<f64>>,
    quit: AtomicBool,
    /// The system couldn't open it.
    pub failed: AtomicBool,
    /// Decoded to its end, for one that doesn't come round.
    pub done: AtomicBool,
}

impl Clip {
    /// Opens the video at `path` and decodes it from `from` seconds on, coming round to
    /// its start at its end where it `looped`.
    pub fn open(path: &Path, looped: bool, from: f64) -> Arc<Clip> {
        let clip = Arc::new(Clip::default());
        if let Ok(mut s) = clip.seek.lock() {
            *s = Some(from.max(0.0));
        }
        let feed = clip.clone();
        let path = path.to_path_buf();
        let _ = std::thread::Builder::new()
            .name("loom-weft-video".into())
            .spawn(move || decode(&feed, path, looped));
        clip
    }

    /// Its length in seconds, once it's known.
    pub fn secs(&self) -> Option<f64> {
        self.secs.lock().ok().and_then(|s| *s)
    }

    /// Sends it to `secs`: what was decoded ahead goes.
    pub fn seek(&self, secs: f64) {
        if let Ok(mut q) = self.frames.lock() {
            q.clear();
        }
        self.done.store(false, Ordering::Relaxed);
        if let Ok(mut s) = self.seek.lock() {
            *s = Some(secs.max(0.0));
        }
    }

    /// The newest frame due by `at` seconds (on the clip's own count, laps and all),
    /// the ones before it let go; none when none has come due since the last.
    pub fn due(&self, at: f64) -> Option<Frame> {
        let mut q = self.frames.lock().ok()?;
        let mut out = None;
        while q.front().is_some_and(|f| f.at <= at + 0.004) {
            out = q.pop_front();
        }
        out
    }
}

impl Drop for Clip {
    fn drop(&mut self) {
        self.quit.store(true, Ordering::Relaxed);
    }
}

/// The decoding thread: frames into `clip` as they're wanted.
fn decode(clip: &Arc<Clip>, path: PathBuf, looped: bool) {
    let Some(mut r) = sys::Reader::open(&path) else {
        clip.failed.store(true, Ordering::Relaxed);
        return;
    };
    let secs = r.secs();
    if let Ok(mut s) = clip.secs.lock() {
        *s = Some(secs);
    }
    // Each time round adds its length to the frames' times.
    let mut lap = 0.0;
    // Times round in a row that gave no frame: a file that can't be read past where
    // it is stops there rather than coming round for ever.
    let mut empty = 0;
    let turns = r.turns();
    loop {
        // The player lets it go by dropping its clip: only this thread holds it then.
        if clip.quit.load(Ordering::Relaxed) || Arc::strong_count(clip) == 1 {
            return;
        }
        if let Some(to) = clip.seek.lock().ok().and_then(|mut s| s.take()) {
            // A frame or an end from before the seek, come in while it was asked, goes.
            if let Ok(mut q) = clip.frames.lock() {
                q.clear();
            }
            clip.done.store(false, Ordering::Relaxed);
            lap = 0.0;
            empty = 0;
            r.seek(to);
            // Frames before where it was sent, decoded on the way, are skipped below.
            r.skip_to(to);
        }
        let have = clip.frames.lock().map(|q| q.len()).unwrap_or(0);
        if have >= AHEAD || clip.done.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        match r.next() {
            Some(f) => {
                empty = 0;
                let mut f = turned(f, turns);
                f.at += lap;
                if let Ok(mut q) = clip.frames.lock() {
                    q.push_back(f);
                }
            }
            None if looped && secs > 0.0 && empty < 2 => {
                empty += 1;
                lap += secs;
                r.seek(0.0);
            }
            None => clip.done.store(true, Ordering::Relaxed),
        }
    }
}

/// A frame turned `turns` quarter turns clockwise, as its file says it's shown: a
/// phone's video is kept on its side, with how to turn it.
fn turned(f: Frame, turns: u32) -> Frame {
    let (w, h) = (f.w as usize, f.h as usize);
    let turns = turns % 4;
    if turns == 0 || f.bgra.len() < w * h * 4 {
        return f;
    }
    let mut out = vec![0u8; w * h * 4];
    let (nw, nh) = if turns == 2 { (w, h) } else { (h, w) };
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = match turns {
                1 => (h - 1 - y, x),
                2 => (w - 1 - x, h - 1 - y),
                _ => (y, w - 1 - x),
            };
            let (from, to) = ((y * w + x) * 4, (ny * nw + nx) * 4);
            out[to..to + 4].copy_from_slice(&f.bgra[from..from + 4]);
        }
    }
    Frame {
        w: nw as u32,
        h: nh as u32,
        bgra: out,
        at: f.at,
    }
}

/// The frame size for a video `w` × `h`: no wider than `WIDE`, each side even.
#[allow(dead_code)]
fn fitted(w: u32, h: u32) -> (u32, u32) {
    if w <= WIDE || w == 0 {
        return (w & !1, h & !1);
    }
    let nh = (u64::from(h) * u64::from(WIDE) / u64::from(w)) as u32;
    (WIDE, (nh & !1).max(2))
}

#[cfg(windows)]
mod sys {
    //! Media Foundation's source reader, with its video processor turning each frame
    //! into 32-bit RGB at the size asked.
    use std::path::Path;

    use windows::core::{GUID, HSTRING};
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

    use super::{fitted, Frame};

    const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

    pub struct Reader {
        r: IMFSourceReader,
        w: u32,
        h: u32,
        stride: i32,
        secs: f64,
        /// Frames before this are decoded and dropped, after a seek.
        from: f64,
        /// When its first frame shows, in the file's own time: Media Foundation doesn't
        /// take an MP4's edit list, which moves a video with B-frames a frame or two
        /// later, so its frames count from it.
        start: f64,
        /// Its first frame, read to find `start`, until it's asked for.
        first: Option<Frame>,
        /// How far its frames are turned to be shown, a quarter clockwise each.
        turns: u32,
        /// Last, so the reader goes before Media Foundation stops.
        _started: Started,
    }

    /// Media Foundation, and COM, started on the decoding thread, and stopped when
    /// this goes, however its reader's opening ends.
    struct Started {
        com: bool,
    }

    impl Started {
        fn new() -> Option<Started> {
            unsafe {
                let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                if MFStartup(MF_VERSION, MFSTARTUP_LITE).is_err() {
                    if com {
                        CoUninitialize();
                    }
                    return None;
                }
                Some(Started { com })
            }
        }
    }

    impl Drop for Started {
        fn drop(&mut self) {
            unsafe {
                let _ = MFShutdown();
                if self.com {
                    CoUninitialize();
                }
            }
        }
    }

    impl Reader {
        pub fn open(path: &Path) -> Option<Reader> {
            let started = Started::new()?;
            unsafe {
                let mut attrs: Option<IMFAttributes> = None;
                MFCreateAttributes(&mut attrs, 1).ok()?;
                let attrs = attrs?;
                attrs
                    .SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)
                    .ok()?;
                let url = HSTRING::from(path.as_os_str());
                let r = MFCreateSourceReaderFromURL(&url, &attrs).ok()?;
                r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)
                    .ok()?;
                r.SetStreamSelection(VIDEO, true).ok()?;
                let native = r.GetNativeMediaType(VIDEO, 0).ok()?;
                let size = native.GetUINT64(&MF_MT_FRAME_SIZE).ok()?;
                let (nw, nh) = ((size >> 32) as u32, size as u32);
                let (w, h) = fitted(nw, nh);
                // How far it's turned to be shown, clockwise (a phone held upright: 90).
                let rotation = native.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or(0);
                let t = MFCreateMediaType().ok()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).ok()?;
                t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).ok()?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, (u64::from(w) << 32) | u64::from(h))
                    .ok()?;
                r.SetCurrentMediaType(VIDEO, None, &t).ok()?;
                let secs = r
                    .GetPresentationAttribute(
                        MF_SOURCE_READER_MEDIASOURCE.0 as u32,
                        &MF_PD_DURATION,
                    )
                    .ok()
                    .and_then(|v| u64::try_from(&v).ok())
                    .map_or(0.0, |n| n as f64 / 1e7);
                let mut out = Reader {
                    r,
                    w,
                    h,
                    stride: (w * 4) as i32,
                    secs,
                    from: 0.0,
                    start: 0.0,
                    first: None,
                    turns: rotation / 90 % 4,
                    _started: started,
                };
                out.took();
                let mut first = out.next()?;
                out.start = first.at;
                first.at = 0.0;
                out.first = Some(first);
                Some(out)
            }
        }

        /// The size and rows of the frames it gives now.
        fn took(&mut self) {
            unsafe {
                let Ok(t) = self.r.GetCurrentMediaType(VIDEO) else {
                    return;
                };
                if let Ok(size) = t.GetUINT64(&MF_MT_FRAME_SIZE) {
                    self.w = (size >> 32) as u32;
                    self.h = size as u32;
                }
                self.stride = t
                    .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                    .map(|s| s as i32)
                    .unwrap_or((self.w * 4) as i32);
            }
        }

        pub fn secs(&self) -> f64 {
            self.secs
        }

        pub fn turns(&self) -> u32 {
            self.turns
        }

        pub fn seek(&mut self, secs: f64) {
            self.first = None;
            let at = PROPVARIANT::from(((secs + self.start) * 1e7) as i64);
            unsafe {
                let _ = self.r.SetCurrentPosition(&GUID::zeroed(), &at);
            }
        }

        pub fn skip_to(&mut self, secs: f64) {
            self.from = secs;
        }

        pub fn next(&mut self) -> Option<Frame> {
            if let Some(f) = self.first.take() {
                if f.at + 0.02 >= self.from {
                    self.from = 0.0;
                    return Some(f);
                }
            }
            loop {
                let (mut flags, mut ts, mut sample) = (0u32, 0i64, None);
                unsafe {
                    self.r
                        .ReadSample(
                            VIDEO,
                            0,
                            None,
                            Some(&mut flags),
                            Some(&mut ts),
                            Some(&mut sample),
                        )
                        .ok()?;
                }
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    return None;
                }
                if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                    self.took();
                }
                let Some(sample) = sample else {
                    continue;
                };
                let at = ts as f64 / 1e7 - self.start;
                // Decoded on the way to where it was sent.
                if at + 0.02 < self.from {
                    continue;
                }
                self.from = 0.0;
                return self.copy(&sample, at);
            }
        }

        /// A sample's pixels as BGRA, top row first, opaque.
        fn copy(&self, sample: &IMFSample, at: f64) -> Option<Frame> {
            let (w, h) = (self.w as usize, self.h as usize);
            let row = w * 4;
            let mut bgra = vec![0u8; row * h];
            unsafe {
                let buf = sample.ConvertToContiguousBuffer().ok()?;
                let mut p = std::ptr::null_mut();
                let mut len = 0u32;
                buf.Lock(&mut p, None, Some(&mut len)).ok()?;
                let stride = self.stride.unsigned_abs() as usize;
                if !p.is_null() && stride >= row && len as usize >= stride * (h - 1) + row {
                    let data = std::slice::from_raw_parts(p, len as usize);
                    for y in 0..h {
                        // A negative stride's rows go from the bottom up.
                        let from = if self.stride < 0 {
                            (h - 1 - y) * stride
                        } else {
                            y * stride
                        };
                        bgra[y * row..(y + 1) * row].copy_from_slice(&data[from..from + row]);
                    }
                }
                let _ = buf.Unlock();
            }
            for px in bgra.as_chunks_mut::<4>().0 {
                px[3] = 255;
            }
            Some(Frame {
                w: self.w,
                h: self.h,
                bgra,
                at,
            })
        }
    }
}

#[cfg(target_os = "macos")]
mod sys {
    //! AVFoundation's asset reader, decoding each frame into BGRA at the size asked. A
    //! reader can't be sent elsewhere once it reads, so a seek starts another there.
    use std::path::Path;

    use objc2::rc::{autoreleasepool, Retained};
    use objc2::runtime::AnyObject;
    use objc2_av_foundation::{
        AVAssetReader, AVAssetReaderTrackOutput, AVAssetTrack, AVMediaTypeVideo, AVURLAsset,
    };
    use objc2_core_media::{kCMTimePositiveInfinity, CMTime, CMTimeRange};
    use objc2_core_video::{
        kCVPixelFormatType_32BGRA, CVPixelBuffer, CVPixelBufferGetBaseAddress,
        CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight, CVPixelBufferGetWidth,
        CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    };
    use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

    use super::{fitted, Frame};

    pub struct Reader {
        asset: Retained<AVURLAsset>,
        track: Retained<AVAssetTrack>,
        reader: Option<Retained<AVAssetReader>>,
        output: Option<Retained<AVAssetReaderTrackOutput>>,
        w: u32,
        h: u32,
        secs: f64,
        /// Frames before this are decoded and dropped, after a seek.
        from: f64,
        /// How far its frames are turned to be shown, a quarter clockwise each.
        turns: u32,
    }

    impl Reader {
        pub fn open(path: &Path) -> Option<Reader> {
            autoreleasepool(|_| unsafe {
                let url = NSURL::fileURLWithPath(&NSString::from_str(path.to_str()?));
                let asset = AVURLAsset::URLAssetWithURL_options(&url, None);
                #[allow(deprecated)]
                let tracks = asset.tracksWithMediaType(AVMediaTypeVideo?);
                let track = tracks.firstObject()?;
                let size = track.naturalSize();
                let (w, h) = fitted(size.width as u32, size.height as u32);
                // A phone held upright keeps its video on its side, turned a quarter.
                let t = track.preferredTransform();
                let turns = match (t.a.round() as i32, t.b.round() as i32) {
                    (0, 1) => 1,
                    (-1, 0) => 2,
                    (0, -1) => 3,
                    _ => 0,
                };
                let secs = asset.duration().seconds();
                let mut out = Reader {
                    asset,
                    track,
                    reader: None,
                    output: None,
                    w,
                    h,
                    secs: if secs.is_finite() { secs.max(0.0) } else { 0.0 },
                    from: 0.0,
                    turns,
                };
                out.start(0.0)?;
                Some(out)
            })
        }

        /// A reader from `from` seconds on, in place of the one it had.
        fn start(&mut self, from: f64) -> Option<()> {
            unsafe {
                if let Some(r) = self.reader.take() {
                    r.cancelReading();
                }
                self.output = None;
                let reader = AVAssetReader::assetReaderWithAsset_error(&self.asset).ok()?;
                let keys = [
                    NSString::from_str("PixelFormatType"),
                    NSString::from_str("Width"),
                    NSString::from_str("Height"),
                ];
                let values = [
                    NSNumber::new_u32(kCVPixelFormatType_32BGRA),
                    NSNumber::new_u32(self.w),
                    NSNumber::new_u32(self.h),
                ];
                let k: Vec<&NSString> = keys.iter().map(|k| &**k).collect();
                let v: Vec<&AnyObject> = values.iter().map(|v| -> &AnyObject { v }).collect();
                let settings: Retained<NSDictionary<NSString, AnyObject>> =
                    NSDictionary::from_slices(&k, &v);
                let output =
                    AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
                        &self.track,
                        Some(&settings),
                    );
                output.setAlwaysCopiesSampleData(false);
                if from > 0.0 {
                    reader.setTimeRange(CMTimeRange {
                        start: CMTime::with_seconds(from, 600),
                        duration: kCMTimePositiveInfinity,
                    });
                }
                if !reader.canAddOutput(&output) {
                    return None;
                }
                reader.addOutput(&output);
                if !reader.startReading() {
                    return None;
                }
                self.reader = Some(reader);
                self.output = Some(output);
                Some(())
            }
        }

        pub fn secs(&self) -> f64 {
            self.secs
        }

        pub fn turns(&self) -> u32 {
            self.turns
        }

        pub fn seek(&mut self, secs: f64) {
            let _ = autoreleasepool(|_| self.start(secs));
        }

        pub fn skip_to(&mut self, secs: f64) {
            self.from = secs;
        }

        pub fn next(&mut self) -> Option<Frame> {
            autoreleasepool(|_| loop {
                let sample = unsafe { self.output.as_ref()?.copyNextSampleBuffer() }?;
                let at = unsafe { sample.presentation_time_stamp().seconds() };
                // Decoded on the way to where it was sent.
                if at + 0.02 < self.from {
                    continue;
                }
                let Some(pixels) = (unsafe { sample.image_buffer() }) else {
                    continue;
                };
                self.from = 0.0;
                return copy(&pixels, at);
            })
        }
    }

    /// A frame's pixels as BGRA, top row first, opaque.
    fn copy(pixels: &CVPixelBuffer, at: f64) -> Option<Frame> {
        if unsafe { CVPixelBufferLockBaseAddress(pixels, CVPixelBufferLockFlags::ReadOnly) } != 0 {
            return None;
        }
        let (w, h) = (
            CVPixelBufferGetWidth(pixels),
            CVPixelBufferGetHeight(pixels),
        );
        let row = CVPixelBufferGetBytesPerRow(pixels);
        let base = CVPixelBufferGetBaseAddress(pixels) as *const u8;
        let mut bgra = vec![0u8; w * h * 4];
        if !base.is_null() && row >= w * 4 {
            for y in 0..h {
                let from = unsafe { std::slice::from_raw_parts(base.add(y * row), w * 4) };
                bgra[y * w * 4..(y + 1) * w * 4].copy_from_slice(from);
            }
        }
        unsafe {
            CVPixelBufferUnlockBaseAddress(pixels, CVPixelBufferLockFlags::ReadOnly);
        }
        for px in bgra.as_chunks_mut::<4>().0 {
            px[3] = 255;
        }
        Some(Frame {
            w: w as u32,
            h: h as u32,
            bgra,
            at,
        })
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod sys {
    //! No decoder here: the player shows the video's poster, and plays its sound.
    use std::path::Path;

    use super::Frame;

    pub struct Reader;

    impl Reader {
        pub fn open(_path: &Path) -> Option<Reader> {
            None
        }
        pub fn secs(&self) -> f64 {
            0.0
        }
        pub fn turns(&self) -> u32 {
            0
        }
        pub fn seek(&mut self, _secs: f64) {}
        pub fn skip_to(&mut self, _secs: f64) {}
        pub fn next(&mut self) -> Option<Frame> {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame turned as its file says: each quarter clockwise.
    #[test]
    fn a_frame_turns_as_its_file_says() {
        // A B C on a row, 3 × 1.
        let f = || Frame {
            w: 3,
            h: 1,
            bgra: [1u8, 2, 3].iter().flat_map(|k| [*k; 4]).collect(),
            at: 0.5,
        };
        let px = |f: &Frame| f.bgra.chunks(4).map(|p| p[0]).collect::<Vec<u8>>();
        let a = turned(f(), 1);
        // A quarter clockwise: the row's start at the top.
        assert_eq!((a.w, a.h, px(&a)), (1, 3, vec![1, 2, 3]));
        let b = turned(f(), 2);
        assert_eq!((b.w, b.h, px(&b)), (3, 1, vec![3, 2, 1]));
        let c = turned(f(), 3);
        assert_eq!((c.w, c.h, px(&c)), (1, 3, vec![3, 2, 1]));
        assert_eq!(turned(f(), 4).bgra, f().bgra);
        assert_eq!(c.at, 0.5);
    }

    /// A phone's video, kept on its side, is turned upright: the gallery's clip, said
    /// to be shown a quarter anticlockwise (LOOM_TURNED, made by ffmpeg's
    /// `-display_rotation 90`), comes out tall with its sky on the left.
    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn a_turned_video_is_shown_upright() {
        let Ok(path) = std::env::var("LOOM_TURNED") else {
            return;
        };
        let mut r = sys::Reader::open(Path::new(&path)).unwrap();
        assert_eq!(r.turns(), 3);
        let f = turned(r.next().unwrap(), r.turns());
        assert_eq!((f.w, f.h), (360, 640));
        let left = &f.bgra[(320 * 360 + 10) * 4..(320 * 360 + 10) * 4 + 4];
        assert!(left[0] > left[2], "{left:?}");
    }

    #[test]
    fn a_frame_is_no_wider_than_wide_and_even() {
        assert_eq!(fitted(640, 360), (640, 360));
        assert_eq!(fitted(1920, 1080), (1280, 720));
        assert_eq!(fitted(3840, 2161), (1280, 720));
        assert_eq!(fitted(641, 361), (640, 360));
    }

    #[test]
    fn the_frame_due_is_the_newest_by_then() {
        let clip = Clip::default();
        for k in 0..5 {
            clip.frames.lock().unwrap().push_back(Frame {
                w: 2,
                h: 2,
                bgra: vec![k; 16],
                at: f64::from(k) / 30.0,
            });
        }
        assert!(clip.due(-0.1).is_none());
        let f = clip.due(0.07).unwrap();
        assert_eq!(f.bgra[0], 2);
        assert!(clip.due(0.07).is_none());
        assert_eq!(clip.due(1.0).unwrap().bgra[0], 4);
        clip.seek(3.0);
        assert!(clip.frames.lock().unwrap().is_empty());
    }

    /// The gallery's clip, decoded by this system, where it has a decoder.
    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn the_gallerys_clip_decodes() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../design/weft/media/voss.mp4");
        let mut r = sys::Reader::open(&path).expect("the system opens an MP4");
        assert!((r.secs() - 6.0).abs() < 0.1, "{}", r.secs());
        let f = r.next().expect("a first frame");
        assert_eq!((f.w, f.h), (640, 360));
        assert_eq!(f.bgra.len(), 640 * 360 * 4);
        assert!(f.at < 0.05, "{}", f.at);
        // The sky at the top is dark blue, the lights green over it.
        let top = &f.bgra[(10 * 640 + 320) * 4..(10 * 640 + 320) * 4 + 4];
        assert!(top[0] > top[2], "{top:?}");
        r.seek(3.0);
        r.skip_to(3.0);
        let later = r.next().unwrap();
        assert!((later.at - 3.0).abs() < 0.1, "{}", later.at);
    }
}
