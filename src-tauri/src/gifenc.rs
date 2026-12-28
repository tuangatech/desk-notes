//! The GIF of a screen recording (spec 19.3, technical design 21.1). No Tauri, no window, no
//! clock: frames in, bytes out, so that all of it is tested.
//!
//! The compression is lossless to the eye and always on; the quality only chooses how much is
//! given up (colours and scale):
//!
//! 1. a frame like the one before (within [`TOLERANCE`]) is not stored (the recorder's job, with
//!    [`same_frame`]), and the one before is shown for longer;
//! 2. one palette for the whole clip, from a sample of its frames, so colours do not flicker and
//!    the same colour is always the same index;
//! 3. each frame holds only the box that changed since the one before, the rest transparent,
//!    drawn on top of it (disposal "keep");
//! 4. no dither: measured on a real clip it made the file 35 to 40 % bigger and put a dotted
//!    texture on flat colours, so the quality does not offer it;
//! 5. LZW, by the `gif` crate.

use std::collections::{HashMap, HashSet};
use std::io::{self, Write};

use color_quant::NeuQuant;
use gif::{DisposalMethod, Encoder, Frame, Repeat};

/// A picture wider than this is made smaller, at any quality.
pub const MAX_WIDTH: u32 = 1000;
/// The same at Low.
pub const MAX_WIDTH_LOW: u32 = 640;
/// Two pixels are the same when no channel differs by more than this (noise, not change).
pub const TOLERANCE: u8 = 4;
/// Frames looked at to make the palette.
const SAMPLE_FRAMES: usize = 20;
/// Pixels given to NeuQuant, at most.
const SAMPLE_PIXELS: usize = 400_000;
/// NeuQuant's speed against quality (1 is best and slowest, 30 the quickest). It was 10 until
/// 2026-12-23; on a moving clip of 82 frames the palette's error fell from 43.4 dB (PSNR) at 10
/// to 45.4 at 3 and 46.4 at 1, for a quarter of a second more once per clip, and the file size
/// stayed within 3 %. More sample frames did not help (the pixels taken stay 400 000).
const SAMPLE_FACTOR: i32 = 1;
/// A delay under this is shown as 10 by browsers, so none is written shorter (hundredths of a second).
const MIN_DELAY: i64 = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Quality {
    Low,
    #[default]
    Medium,
    High,
}

impl Quality {
    /// The name the settings file and the pages know it by.
    pub fn name(self) -> &'static str {
        match self {
            Quality::Low => "low",
            Quality::Medium => "medium",
            Quality::High => "high",
        }
    }

    pub fn named(name: &str) -> Option<Quality> {
        [Quality::Low, Quality::Medium, Quality::High]
            .into_iter()
            .find(|quality| quality.name() == name)
    }

    /// The palette's size, with the transparent colour in it.
    pub fn colours(self) -> usize {
        match self {
            Quality::Low => 64,
            Quality::Medium => 128,
            Quality::High => 256,
        }
    }
}

/// The size of the pictures in the file: the area's own, unless it is wider than the quality's
/// limit ([`MAX_WIDTH_LOW`] at Low, else [`MAX_WIDTH`]). At least one pixel each way.
pub fn working_size(width: u32, height: u32, quality: Quality) -> (u32, u32) {
    let widest = match quality {
        Quality::Low => MAX_WIDTH_LOW,
        Quality::Medium | Quality::High => MAX_WIDTH,
    };
    let scale = (f64::from(widest) / f64::from(width)).min(1.0);
    let size = |n: u32| ((f64::from(n) * scale).round() as u32).max(1);
    (size(width), size(height))
}

/// Whether two RGBA pictures of the same size show the same thing, give or take noise.
pub fn same_frame(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.as_chunks::<4>()
            .0
            .iter()
            .zip(b.as_chunks::<4>().0.iter())
            .all(|(p, q)| {
                p[0].abs_diff(q[0]) <= TOLERANCE
                    && p[1].abs_diff(q[1]) <= TOLERANCE
                    && p[2].abs_diff(q[2]) <= TOLERANCE
            })
}

/// How many pixels the changed box of two RGBA pictures of the same width holds, as the
/// encoder will write it: the bounding box of the pixels that differ by more than `TOLERANCE`.
pub fn changed_area(a: &[u8], b: &[u8], width: usize) -> u64 {
    if width == 0 || a.len() != b.len() {
        return 0;
    }
    let row = width * 4;
    let (mut left, mut right) = (usize::MAX, 0);
    let (mut top, mut bottom) = (usize::MAX, 0);
    for (y, (ra, rb)) in a.chunks_exact(row).zip(b.chunks_exact(row)).enumerate() {
        let differs = |(p, q): (&[u8; 4], &[u8; 4])| {
            p[..3]
                .iter()
                .zip(&q[..3])
                .any(|(u, v)| u.abs_diff(*v) > TOLERANCE)
        };
        let mut pixels = ra
            .as_chunks::<4>()
            .0
            .iter()
            .zip(rb.as_chunks::<4>().0.iter());
        let Some(first) = pixels.clone().position(differs) else {
            continue;
        };
        let last = pixels.rposition(differs).unwrap_or(first);
        left = left.min(first);
        right = right.max(last);
        top = top.min(y);
        bottom = y;
    }
    if top == usize::MAX {
        return 0;
    }
    ((right - left + 1) * (bottom - top + 1)) as u64
}

/// About how many bytes of GIF a changed box of `pixels` costs, for 64, 128 and 256 colours:
/// the figures of technical design 21.8 (0.12, 0.15, 0.18) times 1.93, from four real recordings
/// of a game (technical design 21.12), which came out 1.7 to 2.2 times bigger than that.
pub fn estimated_bytes(pixels: u64, quality: Quality) -> u64 {
    let per_pixel = match quality {
        Quality::Low => 0.232,
        Quality::Medium => 0.29,
        Quality::High => 0.348,
    };
    (pixels as f64 * per_pixel) as u64
}

/// The box (left, top, width, height) where two pictures of indexes differ; none when they do not.
pub fn changed_box(a: &[u8], b: &[u8], width: usize) -> Option<(usize, usize, usize, usize)> {
    if width == 0 || a.len() != b.len() {
        return None;
    }
    let (mut left, mut right) = (usize::MAX, 0);
    let (mut top, mut bottom) = (usize::MAX, 0);
    for (y, (ra, rb)) in a.chunks_exact(width).zip(b.chunks_exact(width)).enumerate() {
        if ra == rb {
            continue;
        }
        let first = ra.iter().zip(rb).position(|(p, q)| p != q).unwrap_or(0);
        let last = ra.iter().zip(rb).rposition(|(p, q)| p != q).unwrap_or(0);
        left = left.min(first);
        right = right.max(last);
        top = top.min(y);
        bottom = y;
    }
    (top != usize::MAX).then(|| (left, top, right - left + 1, bottom - top + 1))
}

/// The palette of a clip and the way to find a pixel's index in it. The last colour is the
/// transparent one; no pixel is ever given it.
pub struct Mapper {
    colours: Vec<[u8; 3]>,
    /// NeuQuant's net, when the clip has more colours than the palette holds; else the colours
    /// are the clip's own and the nearest is looked for by distance.
    net: Option<NeuQuant>,
    cache: HashMap<u32, u8>,
}

impl Mapper {
    /// From sample pictures (RGBA, all of one size). `total` colours with the transparent one.
    pub fn build(samples: &[Vec<u8>], total: usize) -> Mapper {
        let real = total.clamp(2, 256) - 1;
        let mut unique: HashSet<u32> = HashSet::new();
        let mut exact = true;
        'all: for sample in samples {
            for p in sample.as_chunks::<4>().0.iter() {
                unique.insert(pack(p[0], p[1], p[2]));
                if unique.len() > real {
                    exact = false;
                    break 'all;
                }
            }
        }
        let (mut colours, net) = if exact {
            let mut list: Vec<u32> = unique.into_iter().collect();
            list.sort_unstable();
            (list.into_iter().map(unpack).collect::<Vec<_>>(), None)
        } else {
            let all: usize = samples.iter().map(|s| s.len() / 4).sum();
            let step = (all / SAMPLE_PIXELS).max(1);
            let mut pixels = Vec::with_capacity(all.min(SAMPLE_PIXELS + 1) * 4);
            let mut n = 0usize;
            for sample in samples {
                for p in sample.as_chunks::<4>().0.iter() {
                    if n.is_multiple_of(step) {
                        pixels.extend_from_slice(&[p[0], p[1], p[2], 255]);
                    }
                    n += 1;
                }
            }
            let net = NeuQuant::new(SAMPLE_FACTOR, real, &pixels);
            let map = net.color_map_rgb();
            let list = map
                .as_chunks::<3>()
                .0
                .iter()
                .map(|c| [c[0], c[1], c[2]])
                .collect();
            (list, Some(net))
        };
        if colours.is_empty() {
            colours.push([0, 0, 0]);
        }
        // The palette is as long as asked (a power of two), the transparent colour last.
        colours.resize(
            total.clamp(2, 256) - 1,
            *colours.last().unwrap_or(&[0, 0, 0]),
        );
        colours.push([0, 0, 0]);
        Mapper {
            colours,
            net,
            cache: HashMap::new(),
        }
    }

    /// The index of the transparent colour.
    pub fn transparent(&self) -> u8 {
        (self.colours.len() - 1) as u8
    }

    /// The palette as the GIF writes it: red, green, blue for each colour.
    pub fn palette(&self) -> Vec<u8> {
        self.colours.iter().flatten().copied().collect()
    }

    /// The indexes of a picture (RGBA), written into `out`.
    pub fn indexes(&mut self, rgba: &[u8], out: &mut Vec<u8>) {
        out.clear();
        out.reserve(rgba.len() / 4);
        for p in rgba.as_chunks::<4>().0.iter() {
            out.push(self.index(p[0], p[1], p[2]));
        }
    }

    fn index(&mut self, r: u8, g: u8, b: u8) -> u8 {
        let key = pack(r, g, b);
        if let Some(&index) = self.cache.get(&key) {
            return index;
        }
        let index = match &self.net {
            Some(net) => net.index_of(&[r, g, b, 255]) as u8,
            None => self.nearest(r, g, b),
        };
        // The cache is a speed-up: a photograph would fill the memory with it.
        if self.cache.len() > 1 << 20 {
            self.cache.clear();
        }
        self.cache.insert(key, index);
        index
    }

    fn nearest(&self, r: u8, g: u8, b: u8) -> u8 {
        let real = self.colours.len() - 1;
        let distance = |c: &[u8; 3]| {
            let d = |x: u8, y: u8| i32::from(x.abs_diff(y)).pow(2);
            d(c[0], r) + d(c[1], g) + d(c[2], b)
        };
        self.colours[..real]
            .iter()
            .enumerate()
            .min_by_key(|(_, c)| distance(c))
            .map_or(0, |(i, _)| i as u8)
    }
}

fn pack(r: u8, g: u8, b: u8) -> u32 {
    (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
}

fn unpack(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

/// What was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    /// Pictures that were given.
    pub given: usize,
    /// Frames in the file (the ones with nothing new in them are merged into the one before).
    pub written: usize,
    pub bytes: u64,
}

#[derive(Debug)]
pub enum EncodeError {
    Io(io::Error),
    Gif(gif::EncodingError),
    Empty,
    Size,
}

impl std::fmt::Display for EncodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EncodeError::Io(e) => write!(f, "{e}"),
            EncodeError::Gif(e) => write!(f, "{e}"),
            EncodeError::Empty => write!(f, "nothing was recorded"),
            EncodeError::Size => write!(f, "the picture is too big for a GIF"),
        }
    }
}

impl EncodeError {
    /// What the bar says: a full disk in plain words, else the error as it is.
    pub fn text(&self) -> String {
        match self {
            EncodeError::Io(e) | EncodeError::Gif(gif::EncodingError::Io(e)) => {
                crate::disk::io_text(e)
            }
            other => other.to_string(),
        }
    }
}

impl From<io::Error> for EncodeError {
    fn from(e: io::Error) -> Self {
        EncodeError::Io(e)
    }
}

impl From<gif::EncodingError> for EncodeError {
    fn from(e: gif::EncodingError) -> Self {
        EncodeError::Gif(e)
    }
}

/// Counts what goes through.
struct Counting<W> {
    inner: W,
    bytes: u64,
}

impl<W: Write> Write for Counting<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.bytes += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// A frame waiting for the delay it will be shown for.
struct Pending {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
    indexes: Vec<u8>,
    transparent: Option<u8>,
    ms: i64,
}

/// Writes the clip: `delays_ms[i]` is how long picture `i` is shown, and `load(i, buf)` puts
/// it (RGBA, `width` by `height`) in `buf`. `progress(done, all)` is called after each.
pub fn encode<W: Write>(
    out: W,
    width: u32,
    height: u32,
    quality: Quality,
    delays_ms: &[u32],
    load: impl FnMut(usize, &mut Vec<u8>) -> io::Result<()>,
    progress: impl FnMut(usize, usize),
) -> Result<Stats, EncodeError> {
    encode_with(out, width, height, quality, true, delays_ms, load, progress)
}

/// `encode`, where `only_changes` false writes every frame whole (to measure what the changed
/// box gains; the app always writes it).
#[allow(clippy::too_many_arguments)]
pub fn encode_with<W: Write>(
    out: W,
    width: u32,
    height: u32,
    quality: Quality,
    only_changes: bool,
    delays_ms: &[u32],
    mut load: impl FnMut(usize, &mut Vec<u8>) -> io::Result<()>,
    mut progress: impl FnMut(usize, usize),
) -> Result<Stats, EncodeError> {
    let count = delays_ms.len();
    if count == 0 {
        return Err(EncodeError::Empty);
    }
    let (w16, h16) = (
        u16::try_from(width).map_err(|_| EncodeError::Size)?,
        u16::try_from(height).map_err(|_| EncodeError::Size)?,
    );
    let (w, h) = (width as usize, height as usize);

    // The palette, from pictures spread over the clip.
    let taken = count.min(SAMPLE_FRAMES);
    let mut samples = Vec::with_capacity(taken);
    for k in 0..taken {
        let mut buf = Vec::new();
        load(
            if taken == 1 {
                0
            } else {
                k * (count - 1) / (taken - 1)
            },
            &mut buf,
        )?;
        samples.push(buf);
    }
    let mut mapper = Mapper::build(&samples, quality.colours());
    drop(samples);

    let mut counted = Counting {
        inner: out,
        bytes: 0,
    };
    let mut encoder = Encoder::new(&mut counted, w16, h16, &mapper.palette())?;
    encoder.set_repeat(Repeat::Infinite)?;

    let mut written = 0usize;
    let mut carry = 0i64;
    let mut flush =
        |encoder: &mut Encoder<&mut Counting<W>>, p: Pending| -> Result<(), EncodeError> {
            let want = p.ms + carry;
            let hundredths = ((want + 5) / 10).clamp(MIN_DELAY, i64::from(u16::MAX));
            carry = want - hundredths * 10;
            let frame = Frame {
                delay: hundredths as u16,
                dispose: DisposalMethod::Keep,
                transparent: p.transparent,
                left: p.left as u16,
                top: p.top as u16,
                width: p.width as u16,
                height: p.height as u16,
                buffer: p.indexes.into(),
                ..Frame::default()
            };
            encoder.write_frame(&frame)?;
            written += 1;
            Ok(())
        };

    let mut rgba = Vec::new();
    let mut now = Vec::new();
    let mut before: Vec<u8> = Vec::new();
    let mut pending: Option<Pending> = None;
    for (i, &delay) in delays_ms.iter().enumerate() {
        load(i, &mut rgba)?;
        mapper.indexes(&rgba, &mut now);
        let ms = i64::from(delay);
        match (pending.as_mut(), changed_box(&before, &now, w)) {
            (None, _) => {
                pending = Some(Pending {
                    left: 0,
                    top: 0,
                    width: w,
                    height: h,
                    indexes: now.clone(),
                    transparent: None,
                    ms,
                });
            }
            // Nothing new: the one before is shown for longer.
            (Some(last), None) => last.ms += ms,
            (Some(_), Some(changed)) => {
                let (left, top, bw, bh) = if only_changes { changed } else { (0, 0, w, h) };
                if let Some(done) = pending.take() {
                    flush(&mut encoder, done)?;
                }
                let clear = mapper.transparent();
                let mut part = Vec::with_capacity(bw * bh);
                for y in top..top + bh {
                    let row = y * w;
                    for x in left..left + bw {
                        let (a, b) = (before[row + x], now[row + x]);
                        part.push(if a == b && only_changes { clear } else { b });
                    }
                }
                pending = Some(Pending {
                    left,
                    top,
                    width: bw,
                    height: bh,
                    indexes: part,
                    transparent: only_changes.then_some(clear),
                    ms,
                });
            }
        }
        std::mem::swap(&mut before, &mut now);
        progress(i + 1, count);
    }
    if let Some(done) = pending.take() {
        flush(&mut encoder, done)?;
    }
    drop(encoder);
    counted.flush()?;
    Ok(Stats {
        given: count,
        written,
        bytes: counted.bytes,
    })
}

/// The plain way, to measure the compression against: a palette made for each whole picture
/// (NeuQuant, as `gif` does it), every frame whole. Not used by the app; built for a debug start
/// and for the tests, one of which is run by hand in a release build.
#[cfg(any(debug_assertions, test))]
pub fn encode_plain<W: Write>(
    out: W,
    width: u32,
    height: u32,
    delays_ms: &[u32],
    mut load: impl FnMut(usize, &mut Vec<u8>) -> io::Result<()>,
) -> Result<u64, EncodeError> {
    let mut counted = Counting {
        inner: out,
        bytes: 0,
    };
    let mut encoder = Encoder::new(&mut counted, width as u16, height as u16, &[])?;
    encoder.set_repeat(Repeat::Infinite)?;
    let mut rgba = Vec::new();
    for (i, &delay) in delays_ms.iter().enumerate() {
        load(i, &mut rgba)?;
        let net = NeuQuant::new(SAMPLE_FACTOR, 256, &rgba);
        let indexes = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| net.index_of(p) as u8)
            .collect::<Vec<_>>();
        let mut frame = Frame {
            width: width as u16,
            height: height as u16,
            palette: Some(net.color_map_rgb()),
            buffer: indexes.into(),
            ..Frame::default()
        };
        frame.delay = ((delay + 5) / 10).max(2) as u16;
        encoder.write_frame(&frame)?;
    }
    drop(encoder);
    counted.flush()?;
    Ok(counted.bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 40;
    const H: usize = 30;

    #[test]
    fn the_changed_area_is_the_box_round_what_moved() {
        let one = picture([10, 10, 10], [200, 0, 0], (2, 3));
        let two = picture([10, 10, 10], [200, 0, 0], (12, 13));
        // The square left (2..7, 3..8) and came (12..17, 13..18): the box is 15 by 15.
        assert_eq!(changed_area(&one, &two, W), 15 * 15);
        assert_eq!(changed_area(&one, &one, W), 0);
        // Noise within the tolerance is no change.
        let mut noisy = one.clone();
        noisy[0] += TOLERANCE;
        assert_eq!(changed_area(&one, &noisy, W), 0);
        noisy[0] += 1;
        assert_eq!(changed_area(&one, &noisy, W), 1);
        assert_eq!(changed_area(&one, &two[..8], W), 0);
    }

    #[test]
    fn the_estimate_grows_with_the_pixels_and_the_colours() {
        assert_eq!(estimated_bytes(0, Quality::Medium), 0);
        assert_eq!(estimated_bytes(1_000_000, Quality::Medium), 290_000);
        assert!(estimated_bytes(1000, Quality::Low) < estimated_bytes(1000, Quality::High));
    }

    /// A flat picture of one colour with a square of another.
    fn picture(background: [u8; 3], square: [u8; 3], at: (usize, usize)) -> Vec<u8> {
        let mut rgba = Vec::new();
        for y in 0..H {
            for x in 0..W {
                let inside = (at.0..at.0 + 5).contains(&x) && (at.1..at.1 + 5).contains(&y);
                let c = if inside { square } else { background };
                rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        rgba
    }

    /// The picture after each frame, each frame's delay and its size.
    type Played = (Vec<Vec<u8>>, Vec<u16>, Vec<(u16, u16)>);

    /// What a viewer shows: the frames drawn one over the other.
    fn play(bytes: &[u8]) -> Played {
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = options.read_info(bytes).unwrap();
        let (w, h) = (usize::from(decoder.width()), usize::from(decoder.height()));
        let mut canvas = vec![0u8; w * h * 4];
        let (mut shown, mut delays, mut sizes) = (Vec::new(), Vec::new(), Vec::new());
        while let Some(frame) = decoder.read_next_frame().unwrap() {
            let (fw, fh) = (usize::from(frame.width), usize::from(frame.height));
            for y in 0..fh {
                for x in 0..fw {
                    let from = (y * fw + x) * 4;
                    if frame.buffer[from + 3] != 0 {
                        let to =
                            ((usize::from(frame.top) + y) * w + usize::from(frame.left) + x) * 4;
                        canvas[to..to + 4].copy_from_slice(&frame.buffer[from..from + 4]);
                    }
                }
            }
            shown.push(canvas.clone());
            delays.push(frame.delay);
            sizes.push((frame.width, frame.height));
        }
        (shown, delays, sizes)
    }

    fn run(pictures: &[Vec<u8>], delays: &[u32], quality: Quality) -> (Vec<u8>, Stats) {
        let mut out = Vec::new();
        let stats = encode(
            &mut out,
            W as u32,
            H as u32,
            quality,
            delays,
            |i, buf| {
                buf.clear();
                buf.extend_from_slice(&pictures[i]);
                Ok(())
            },
            |_, _| {},
        )
        .unwrap();
        (out, stats)
    }

    #[test]
    fn the_size_follows_the_quality_and_never_passes_1000_wide() {
        assert_eq!(working_size(400, 200, Quality::High), (400, 200));
        assert_eq!(working_size(400, 200, Quality::Medium), (400, 200));
        assert_eq!(working_size(400, 200, Quality::Low), (400, 200));
        // Only what is wider than the limit is made smaller.
        assert_eq!(working_size(800, 400, Quality::Medium), (800, 400));
        assert_eq!(working_size(800, 400, Quality::Low), (640, 320));
        assert_eq!(working_size(2000, 1000, Quality::High), (1000, 500));
        assert_eq!(working_size(1600, 800, Quality::Medium), (1000, 500));
        assert_eq!(working_size(1, 1, Quality::Low), (1, 1));
    }

    #[test]
    fn noise_is_the_same_picture_and_a_change_is_not() {
        let a = picture([10, 20, 30], [200, 0, 0], (5, 5));
        let mut noisy = a.clone();
        noisy[0] += TOLERANCE;
        noisy[5] -= TOLERANCE.min(noisy[5]);
        assert!(same_frame(&a, &noisy));
        noisy[8] = noisy[8].saturating_add(TOLERANCE + 1);
        assert!(!same_frame(&a, &noisy));
        assert!(!same_frame(&a, &a[..a.len() - 4]));
    }

    #[test]
    fn the_changed_box_is_where_two_pictures_differ() {
        let a = vec![0u8; 8 * 6];
        assert_eq!(changed_box(&a, &a, 8), None);
        let mut b = a.clone();
        b[2 * 8 + 3] = 1;
        assert_eq!(changed_box(&a, &b, 8), Some((3, 2, 1, 1)));
        b[4 * 8 + 6] = 1;
        b[3 * 8 + 1] = 1;
        assert_eq!(changed_box(&a, &b, 8), Some((1, 2, 6, 3)));
    }

    #[test]
    fn a_flat_clip_keeps_its_colours_exactly_and_a_frame_holds_only_what_moved() {
        let still = ([30, 40, 50], [250, 10, 10]);
        let pictures: Vec<Vec<u8>> = (0..4)
            .map(|i| picture(still.0, still.1, (3 + i * 6, 8)))
            .collect();
        let (bytes, stats) = run(&pictures, &[100; 4], Quality::Medium);
        assert_eq!((stats.given, stats.written), (4, 4));
        let (shown, _, sizes) = play(&bytes);
        for (got, want) in shown.iter().zip(&pictures) {
            assert_eq!(got, want, "a frame is not what was recorded");
        }
        // The first frame is whole; the others are the square's old and new place only.
        assert_eq!(sizes[0], (W as u16, H as u16));
        for size in &sizes[1..] {
            assert!(
                usize::from(size.0) * usize::from(size.1) < W * H / 4,
                "{size:?}"
            );
        }
    }

    #[test]
    fn a_picture_that_adds_nothing_is_shown_for_longer_not_stored() {
        let a = picture([1, 2, 3], [9, 9, 9], (4, 4));
        let b = picture([1, 2, 3], [9, 9, 9], (20, 4));
        let pictures = vec![a.clone(), a.clone(), a, b];
        let (bytes, stats) = run(&pictures, &[125, 125, 125, 125], Quality::High);
        assert_eq!((stats.given, stats.written), (4, 2));
        let (_, delays, _) = play(&bytes);
        // 375 ms and 125 ms, to the nearest hundredth, with the rounding carried on.
        assert_eq!(delays.iter().map(|&d| u32::from(d)).sum::<u32>(), 50);
        assert!(delays[0] >= 37 && delays[0] <= 38, "{delays:?}");
    }

    #[test]
    fn the_time_is_kept_when_each_delay_has_to_be_rounded() {
        let pictures: Vec<Vec<u8>> = (0..16)
            .map(|i| picture([0, 0, 0], [255, 255, 255], (i * 2, 3)))
            .collect();
        let (bytes, _) = run(&pictures, &[125; 16], Quality::Medium);
        let (_, delays, _) = play(&bytes);
        let total: u32 = delays.iter().map(|&d| u32::from(d)).sum();
        assert_eq!(total, 200, "16 frames of 125 ms are 2 seconds");
    }

    #[test]
    fn a_delay_is_never_shorter_than_two_hundredths() {
        let pictures = vec![
            picture([0, 0, 0], [255, 0, 0], (1, 1)),
            picture([0, 0, 0], [255, 0, 0], (9, 1)),
        ];
        let (bytes, _) = run(&pictures, &[3, 3], Quality::Low);
        let (_, delays, _) = play(&bytes);
        assert!(delays.iter().all(|&d| d >= 2), "{delays:?}");
    }

    /// A picture with a smooth change of colour, more than a palette holds.
    fn gradient(shift: usize) -> Vec<u8> {
        let mut rgba = Vec::new();
        for y in 0..H {
            for x in 0..W {
                let v = ((x + shift) * 6 % 256) as u8;
                rgba.extend_from_slice(&[v, (y * 8) as u8, 255 - v, 255]);
            }
        }
        rgba
    }

    #[test]
    fn a_clip_with_more_colours_than_the_palette_is_given_up_to_it_not_broken() {
        let pictures = vec![gradient(0), gradient(0), gradient(3)];
        let (bytes, stats) = run(&pictures, &[100; 3], Quality::Low);
        assert_eq!(stats.given, 3);
        let (shown, _, _) = play(&bytes);
        assert_eq!(shown.len(), stats.written);
        // Close to the colours that were recorded: a palette of 63 steps over this gradient.
        let off = shown[0]
            .as_chunks::<4>()
            .0
            .iter()
            .zip(pictures[0].as_chunks::<4>().0.iter())
            .map(|(a, b)| i32::from(a[0].abs_diff(b[0])))
            .max()
            .unwrap();
        assert!(off < 60, "red is {off} off");
    }

    #[test]
    fn the_same_clip_gives_the_same_bytes_every_time_and_a_still_picture_is_stored_once() {
        let pictures = vec![gradient(0), gradient(0), gradient(0)];
        let (one, stats) = run(&pictures, &[100; 3], Quality::High);
        let (two, _) = run(&pictures, &[100; 3], Quality::High);
        assert_eq!(one, two);
        // The same picture three times is one frame: nothing made them differ.
        assert_eq!(stats.written, 1);
    }

    #[test]
    fn nothing_recorded_is_an_error() {
        let mut out = Vec::new();
        let result = encode(&mut out, 4, 4, Quality::Low, &[], |_, _| Ok(()), |_, _| {});
        assert!(matches!(result, Err(EncodeError::Empty)));
    }

    #[test]
    fn the_progress_counts_every_picture() {
        let pictures = vec![picture([0; 3], [9; 3], (1, 1)); 3];
        let mut seen = Vec::new();
        let mut out = Vec::new();
        encode(
            &mut out,
            W as u32,
            H as u32,
            Quality::Low,
            &[100; 3],
            |i, buf| {
                buf.clear();
                buf.extend_from_slice(&pictures[i]);
                Ok(())
            },
            |done, all| seen.push((done, all)),
        )
        .unwrap();
        assert_eq!(seen, vec![(1, 3), (2, 3), (3, 3)]);
    }
}
