//! Key detection from audio samples.
//!
//! [`KeyDetector`] builds a chromagram, the energy of each of the 12 pitch classes summed over
//! the whole recording, and compares it with the Krumhansl-Kessler key profiles:
//!
//! - **Chromagram:** the samples are mixed to mono and reduced to about 11 kHz by averaging
//!   groups of samples (a box filter: crude, but enough below the 2.1 kHz the chromagram
//!   reads). Every 4096 samples, about 0.37 s, a Hann-windowed spectrum is taken; each bin
//!   between 98 Hz (G2) and 2100 Hz (about C7) that lies within 0.35 semitones of an equal-
//!   tempered note (A = 440 Hz) adds its magnitude to that note's pitch class. Each frame is
//!   scaled to its own loudest pitch class, so quiet passages count as much as loud ones, and
//!   near-silent frames are left out.
//! - **Key:** the chromagram is correlated (Pearson) with the 24 rotations of the major and
//!   minor profiles of Krumhansl and Kessler (1982); the best correlation names the key.
//! - **Confidence:** how far the best correlation lies above the second best, relative to the
//!   best, from 0 to 1. Relative keys (C major, A minor) share all their notes and often come
//!   close, so useful values are small.
//!
//! This is the classic profile method. It reads tonal music with a clear harmony well. On
//! its own it has no notion of modulation: a piece that changes key gets the key it spends the
//! most energy in.
//!
//! Opt-in extras leave that result unchanged:
//!
//! - **Other profiles** ([`Profile`], [`KeyDetector::with_profile`]): key profiles derived
//!   from other corpora, which lean differently between relative and neighbouring keys.
//! - **Key changes** ([`KeyDetector::with_timeline`], [`KeyDetector::finish_timeline`]): the
//!   same method on consecutive windows of the recording, merged where they agree.
//! - **Tuning** ([`KeyDetector::tuning`]): how far the recording's pitch lies from
//!   A = 440 Hz, in cents, from the strongest spectral peaks. A recording a semitone off
//!   reads as being in tune, a semitone away, and so is its key.

use std::sync::{Arc, OnceLock};

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};

use crate::{Mode, MusicalKey};

/// The rate the samples are reduced to before analysis, in Hz.
const ANALYSIS_RATE: f64 = 11_025.0;
/// Samples per spectrum frame (0.37 s at 11.025 kHz).
const FRAME: usize = 4096;
/// Lowest frequency counted (G2), in Hz.
const LOW_HZ: f64 = 98.0;
/// Highest frequency counted (about C7), in Hz.
const HIGH_HZ: f64 = 2100.0;
/// How far a bin may lie from a note's centre and still count, in semitones.
const PITCH_TOLERANCE: f64 = 0.35;
/// A frame whose loudest pitch class is below this adds nothing: its chroma is noise.
const SILENCE: f64 = 1e-3;

/// The shortest stretch of audio [`KeyDetector`] reads a key from, in seconds.
pub const MIN_SECONDS: f64 = 8.0;

/// The Krumhansl–Kessler profile of a major key, from the tonic up.
const MAJOR_PROFILE: [f64; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
/// The Krumhansl–Kessler profile of a minor key, from the tonic up.
const MINOR_PROFILE: [f64; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

/// The key profiles [`KeyDetector`] compares the chromagram with.
///
/// Each is a weight for every pitch class of a major and a minor key, from the tonic up; the
/// values of the other profiles are those Craig Sapp's Humdrum `keycor` tool documents
/// (<https://extras.humdrum.org/man/keycor/>). They come from note counts in scores and are
/// used here unchanged on the chromagram of audio. Which works best depends on the music:
/// compare them on recordings whose keys you know before switching.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Profile {
    /// Krumhansl and Kessler (1982), from listening tests: the default.
    #[default]
    KrumhanslKessler,
    /// Temperley, from the Kostka–Payne harmony textbook's examples. `keycor` notes a strong
    /// tendency to take a minor key's relative major; well balanced for major keys.
    TemperleyKostkaPayne,
    /// Bellman and Budge, from chord counts in classical music.
    BellmanBudge,
}

impl Profile {
    /// The major and minor weights, from the tonic up.
    fn weights(self) -> (&'static [f64; 12], &'static [f64; 12]) {
        match self {
            Self::KrumhanslKessler => (&MAJOR_PROFILE, &MINOR_PROFILE),
            Self::TemperleyKostkaPayne => (
                &[
                    0.748, 0.060, 0.488, 0.082, 0.670, 0.460, 0.096, 0.715, 0.104, 0.366, 0.057,
                    0.400,
                ],
                &[
                    0.712, 0.084, 0.474, 0.618, 0.049, 0.460, 0.105, 0.747, 0.404, 0.067, 0.133,
                    0.330,
                ],
            ),
            Self::BellmanBudge => (
                &[
                    16.80, 0.86, 12.95, 1.41, 13.49, 11.93, 1.25, 20.28, 1.80, 8.04, 0.62, 10.57,
                ],
                &[
                    18.16, 0.69, 12.99, 13.34, 1.07, 11.15, 1.38, 21.07, 7.49, 1.53, 0.92, 10.21,
                ],
            ),
        }
    }
}

/// A stretch of a recording in one key, from [`KeyDetector::finish_timeline`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeySegment {
    /// Where the stretch starts, in seconds from the beginning.
    pub start: f64,
    /// Where it ends, in seconds.
    pub end: f64,
    /// The key over the stretch; the confidence is the lowest of its windows.
    pub estimate: KeyEstimate,
}

/// A key [`KeyDetector::finish`] found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyEstimate {
    /// The key.
    pub key: MusicalKey,
    /// How clearly it wins over the next best key, 0 to 1.
    pub confidence: f64,
}

/// The key [`KeyDetector::finish_harmony`] found, with the shape of the harmony around it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Harmony {
    /// The key, as [`KeyDetector::finish`] gives it.
    pub estimate: KeyEstimate,
    /// The share of each pitch class, counted up from the key's tonic (index 0 is the tonic,
    /// 7 the fifth); the shares sum to 1. Recordings in different keys compare by this shape.
    pub profile: [f64; 12],
    /// How much more major than minor the harmony sounds: the best major key's correlation
    /// minus the best minor key's, roughly −0.5 to 0.5, positive for major.
    pub major_bias: f64,
}

/// Mixes interleaved samples to mono and reduces their rate by an integer factor, averaging
/// each group of samples.
#[derive(Debug, Clone)]
struct Downsampler {
    channels: usize,
    factor: usize,
    sum: f32,
    count: usize,
    /// The output rate, in Hz.
    rate: f64,
}

impl Downsampler {
    /// From `rate` Hz with `channels` interleaved channels to about [`ANALYSIS_RATE`].
    fn new(rate: u32, channels: usize) -> Self {
        let factor = (f64::from(rate) / ANALYSIS_RATE).round().max(1.0) as usize;
        Self {
            channels: channels.max(1),
            factor,
            sum: 0.0,
            count: 0,
            rate: f64::from(rate) / factor as f64,
        }
    }

    /// Feeds interleaved `samples`; each finished output sample goes to `out`. A trailing
    /// partial frame is dropped.
    fn push(&mut self, samples: &[f32], mut out: impl FnMut(f32)) {
        let scale = 1.0 / (self.channels * self.factor) as f32;
        for frame in samples.chunks_exact(self.channels) {
            self.sum += frame.iter().sum::<f32>();
            self.count += 1;
            if self.count == self.factor {
                out(self.sum * scale);
                self.sum = 0.0;
                self.count = 0;
            }
        }
    }
}

/// A periodic Hann window of `n` samples.
fn hann(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| {
            let phase = 2.0 * std::f64::consts::PI * i as f64 / n as f64;
            (0.5 - 0.5 * phase.cos()) as f32
        })
        .collect()
}

/// The FFT plan and window every detector shares: planning costs more than a few seconds of
/// analysis, and both depend only on [`FRAME`].
fn shared() -> &'static (Arc<dyn RealToComplex<f32>>, Vec<f32>) {
    static SHARED: OnceLock<(Arc<dyn RealToComplex<f32>>, Vec<f32>)> = OnceLock::new();
    SHARED.get_or_init(|| {
        (
            RealFftPlanner::<f32>::new().plan_fft_forward(FRAME),
            hann(FRAME),
        )
    })
}

/// A spectral peak counts for the tuning if it reaches this share of its frame's loudest
/// peak; weaker ones are mostly leakage and noise.
const TUNING_PEAK: f32 = 0.1;

/// Reads the key of a recording from its samples.
///
/// Feed the decoded samples with [`process`](Self::process), then call
/// [`finish`](Self::finish). Memory use does not grow with the length of the recording.
///
/// ```
/// use musical_key::{KeyDetector, KeyNotation};
///
/// let rate = 44_100;
/// let mut detector = KeyDetector::new(rate, 1);
/// // Ten seconds of an A minor triad (A3, C4, E4).
/// let samples: Vec<f32> = (0..10 * rate)
///     .map(|n| {
///         let t = n as f32 / rate as f32;
///         [220.0f32, 261.63, 329.63]
///             .iter()
///             .map(|hz| (std::f32::consts::TAU * hz * t).sin() * 0.2)
///             .sum()
///     })
///     .collect();
/// detector.process(&samples);
/// let found = detector.finish().expect("a key");
/// assert_eq!(found.key.label(KeyNotation::Standard), "A minor");
/// ```
pub struct KeyDetector {
    downsampler: Downsampler,
    fft: Arc<dyn RealToComplex<f32>>,
    window: &'static [f32],
    input: Vec<f32>,
    output: Vec<Complex<f32>>,
    /// The magnitude of each bin of the last spectrum.
    magnitudes: Vec<f32>,
    /// FFT scratch space, so a frame allocates nothing.
    scratch: Vec<Complex<f32>>,
    /// The current call's input, mixed to mono and downsampled; kept to reuse its allocation.
    mono: Vec<f32>,
    /// Mono samples of the frame being filled.
    block: Vec<f32>,
    /// The pitch class each spectrum bin counts for, if any.
    classes: Vec<Option<usize>>,
    chroma: [f64; 12],
    frames: usize,
    profile: Profile,
    /// Frames per timeline window, if a timeline is kept.
    window_frames: Option<usize>,
    /// The chromagram of each finished timeline window.
    windows: Vec<[f64; 12]>,
    /// The chromagram of the timeline window being filled.
    current: [f64; 12],
    /// The tuning as a weighted sum of unit vectors, one turn per semitone.
    tuning: (f64, f64),
}

impl std::fmt::Debug for KeyDetector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyDetector")
            .field("rate", &self.downsampler.rate)
            .field("frames", &self.frames)
            .field("chroma", &self.chroma)
            .finish_non_exhaustive()
    }
}

impl KeyDetector {
    /// A detector for samples at `rate` Hz with `channels` interleaved channels.
    #[must_use]
    pub fn new(rate: u32, channels: usize) -> Self {
        let downsampler = Downsampler::new(rate, channels);
        let (fft, window) = shared();
        let fft = Arc::clone(fft);
        let output = fft.make_output_vec();
        let bin_hz = downsampler.rate / FRAME as f64;
        let classes = (0..output.len())
            .map(|bin| {
                let hz = bin as f64 * bin_hz;
                if !(LOW_HZ..=HIGH_HZ).contains(&hz) {
                    return None;
                }
                // Semitones from A4; A is pitch class 9.
                let semitones = 12.0 * (hz / 440.0).log2();
                let nearest = semitones.round();
                ((semitones - nearest).abs() <= PITCH_TOLERANCE)
                    .then(|| (nearest as i64 + 9).rem_euclid(12) as usize)
            })
            .collect();
        Self {
            input: fft.make_input_vec(),
            window,
            magnitudes: vec![0.0; output.len()],
            scratch: fft.make_scratch_vec(),
            mono: Vec::new(),
            block: Vec::with_capacity(FRAME),
            downsampler,
            output,
            fft,
            classes,
            chroma: [0.0; 12],
            frames: 0,
            profile: Profile::default(),
            window_frames: None,
            windows: Vec::new(),
            current: [0.0; 12],
            tuning: (0.0, 0.0),
        }
    }

    /// Compares with `profile` instead of the Krumhansl–Kessler profiles.
    #[must_use]
    pub fn with_profile(mut self, profile: Profile) -> Self {
        self.profile = profile;
        self
    }

    /// Keeps a key timeline over windows of `seconds` (at least [`MIN_SECONDS`]) for
    /// [`finish_timeline`](Self::finish_timeline). Memory then grows by 96 bytes per window.
    #[must_use]
    pub fn with_timeline(mut self, seconds: f64) -> Self {
        let seconds = if seconds.is_finite() {
            seconds.max(MIN_SECONDS)
        } else {
            MIN_SECONDS
        };
        // At least one frame; the cast saturates for absurd lengths.
        let frames = (seconds * self.downsampler.rate / FRAME as f64)
            .ceil()
            .max(1.0) as usize;
        self.window_frames = Some(frames);
        self
    }

    /// Feeds interleaved samples, nominally between −1.0 and 1.0.
    pub fn process(&mut self, samples: &[f32]) {
        let mut mono = std::mem::take(&mut self.mono);
        mono.clear();
        self.downsampler.push(samples, |s| mono.push(s));
        for &sample in &mono {
            self.block.push(sample);
            if self.block.len() == FRAME {
                self.frame();
                self.block.clear();
            }
        }
        self.mono = mono;
    }

    /// Adds one spectrum frame to the chromagram.
    fn frame(&mut self) {
        for ((x, s), w) in self.input.iter_mut().zip(&self.block).zip(self.window) {
            *x = s * w;
        }
        // The buffers have the plan's own lengths, so the transform cannot fail.
        if self
            .fft
            .process_with_scratch(&mut self.input, &mut self.output, &mut self.scratch)
            .is_err()
        {
            return;
        }
        for (magnitude, bin) in self.magnitudes.iter_mut().zip(&self.output) {
            *magnitude = bin.norm();
        }
        let mut frame = [0.0f64; 12];
        for (magnitude, class) in self.magnitudes.iter().zip(&self.classes) {
            if let Some(class) = class {
                frame[*class] += f64::from(*magnitude);
            }
        }
        let loudest = frame.iter().copied().fold(0.0, f64::max);
        if loudest > SILENCE {
            for (sum, value) in self.chroma.iter_mut().zip(frame) {
                *sum += value / loudest;
            }
            if self.window_frames.is_some() {
                for (sum, value) in self.current.iter_mut().zip(frame) {
                    *sum += value / loudest;
                }
            }
            self.add_tuning();
        }
        self.frames += 1;
        if let Some(frames) = self.window_frames {
            if self.frames.is_multiple_of(frames) {
                self.windows.push(std::mem::take(&mut self.current));
            }
        }
    }

    /// Adds the frame's spectral peaks to the tuning estimate: each peak's distance from the
    /// nearest equal-tempered note, as an angle (a semitone is a full turn), weighted by its
    /// magnitude. The peak frequency is refined by fitting a parabola to the log magnitude of
    /// the peak bin and its neighbours.
    fn add_tuning(&mut self) {
        let bin_hz = self.downsampler.rate / FRAME as f64;
        let low = ((LOW_HZ / bin_hz).floor() as usize).max(1);
        let high = ((HIGH_HZ / bin_hz).ceil() as usize).min(self.magnitudes.len() - 2);
        let Some(range) = self.magnitudes.get(low - 1..=high + 1) else {
            return;
        };
        let loudest = range.iter().copied().fold(0.0f32, f32::max);
        if loudest <= 0.0 {
            return;
        }
        for (offset, bins) in range.windows(3).enumerate() {
            let [left, peak, right] = [bins[0], bins[1], bins[2]];
            if peak < TUNING_PEAK * loudest || peak <= left || peak < right {
                continue;
            }
            let (a, b, c) = (
                f64::from(left.max(f32::MIN_POSITIVE)).ln(),
                f64::from(peak).ln(),
                f64::from(right.max(f32::MIN_POSITIVE)).ln(),
            );
            let curve = a - 2.0 * b + c;
            let shift = if curve < 0.0 {
                (0.5 * (a - c) / curve).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            let hz = ((low + offset) as f64 + shift) * bin_hz;
            let semitones = 12.0 * (hz / 440.0).log2();
            let angle = std::f64::consts::TAU * (semitones - semitones.round());
            let weight = f64::from(peak);
            self.tuning.0 += weight * angle.cos();
            self.tuning.1 += weight * angle.sin();
        }
    }

    /// The seconds of audio analysed so far.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.frames as f64 * FRAME as f64 / self.downsampler.rate
    }

    /// How far the recording's pitch lies from equal temperament at A = 440 Hz, in cents
    /// (−50 to +50): about −32 for A = 432 Hz, +7.9 for A = 442 Hz. `None` before any pitched
    /// frame.
    ///
    /// Only the deviation within a semitone can be told: A = 415 Hz, a semitone below, reads
    /// as about −1 cent. The key detection itself assumes A = 440 Hz; a recording a quarter
    /// tone off falls between the notes and gives a weak key.
    #[must_use]
    pub fn tuning(&self) -> Option<f64> {
        let (x, y) = self.tuning;
        (x != 0.0 || y != 0.0).then(|| y.atan2(x) / std::f64::consts::TAU * 100.0)
    }

    /// The key; `None` for less than [`MIN_SECONDS`] of audio or no pitched content.
    #[must_use]
    pub fn finish(self) -> Option<KeyEstimate> {
        self.finish_harmony().map(|harmony| harmony.estimate)
    }

    /// The key with the pitch-class profile it was read from; `None` as for
    /// [`finish`](Self::finish).
    #[must_use]
    pub fn finish_harmony(self) -> Option<Harmony> {
        if self.seconds() < MIN_SECONDS {
            return None;
        }
        harmony(&self.chroma, self.profile)
    }

    /// The keys over time: one [`KeySegment`] per run of timeline windows
    /// ([`with_timeline`](Self::with_timeline)) that agree on the key, in order. Windows
    /// without a key (silence, noise) are left out, so segments can have gaps. The last
    /// window may be shorter; under [`MIN_SECONDS`] it joins the window before it.
    ///
    /// Without a timeline the whole recording is one window, and the result is the key of
    /// [`finish`](Self::finish) as a single segment. Empty for less than [`MIN_SECONDS`] of
    /// audio.
    #[must_use]
    pub fn finish_timeline(mut self) -> Vec<KeySegment> {
        let total = self.seconds();
        if total < MIN_SECONDS {
            return Vec::new();
        }
        let window = match self.window_frames {
            Some(frames) => frames as f64 * FRAME as f64 / self.downsampler.rate,
            None => {
                return self
                    .finish_harmony_ref()
                    .map(|h| KeySegment {
                        start: 0.0,
                        end: total,
                        estimate: h.estimate,
                    })
                    .into_iter()
                    .collect()
            }
        };
        // The window being filled: its own, or merged into the last full one when short.
        let rest = total - window * self.windows.len() as f64;
        if rest > 0.0 {
            match self.windows.last_mut() {
                Some(last) if rest < MIN_SECONDS => {
                    for (sum, value) in last.iter_mut().zip(self.current) {
                        *sum += value;
                    }
                }
                _ => self.windows.push(self.current),
            }
        }
        let mut segments: Vec<KeySegment> = Vec::new();
        for (i, chroma) in self.windows.iter().enumerate() {
            let start = window * i as f64;
            let end = (start + window).min(total);
            let end = if i + 1 == self.windows.len() {
                total
            } else {
                end
            };
            let Some(found) = harmony(chroma, self.profile) else {
                continue;
            };
            match segments.last_mut() {
                Some(last) if last.estimate.key == found.estimate.key && last.end == start => {
                    last.end = end;
                    last.estimate.confidence =
                        last.estimate.confidence.min(found.estimate.confidence);
                }
                _ => segments.push(KeySegment {
                    start,
                    end,
                    estimate: found.estimate,
                }),
            }
        }
        segments
    }

    /// [`finish_harmony`](Self::finish_harmony) without giving up the detector.
    fn finish_harmony_ref(&self) -> Option<Harmony> {
        harmony(&self.chroma, self.profile)
    }
}

/// The key of a chromagram by `profile`; `None` without pitched content.
fn harmony(chroma: &[f64; 12], profile: Profile) -> Option<Harmony> {
    let total: f64 = chroma.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let (major, minor) = profile.weights();
    let mut scores: Vec<(MusicalKey, f64)> = (0..24u8)
        .filter_map(MusicalKey::from_index)
        .map(|key| {
            let weights = match key.mode() {
                Mode::Major => major,
                Mode::Minor => minor,
            };
            let tonic = usize::from(key.tonic());
            let rotated: [f64; 12] =
                std::array::from_fn(|class| weights[(class + 12 - tonic) % 12]);
            (key, pearson(chroma, &rotated))
        })
        .collect();
    scores.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (key, best) = *scores.first()?;
    if !best.is_finite() || best <= 0.0 {
        return None;
    }
    let second = scores.get(1).map_or(0.0, |s| s.1);
    let best_in = |mode: Mode| {
        scores
            .iter()
            .find(|(key, _)| key.mode() == mode)
            .map_or(0.0, |(_, score)| *score)
    };
    let tonic = usize::from(key.tonic());
    let shape = std::array::from_fn(|step| chroma[(tonic + step) % 12] / total);
    Some(Harmony {
        estimate: KeyEstimate {
            key,
            confidence: ((best - second) / best).clamp(0.0, 1.0),
        },
        profile: shape,
        major_bias: best_in(Mode::Major) - best_in(Mode::Minor),
    })
}

/// Pearson correlation of two vectors of the same length; 0 when either is constant.
fn pearson(a: &[f64; 12], b: &[f64; 12]) -> f64 {
    let n = a.len() as f64;
    let mean_a = a.iter().sum::<f64>() / n;
    let mean_b = b.iter().sum::<f64>() / n;
    let (mut cov, mut var_a, mut var_b) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        cov += (x - mean_a) * (y - mean_b);
        var_a += (x - mean_a).powi(2);
        var_b += (y - mean_b).powi(2);
    }
    let denominator = (var_a * var_b).sqrt();
    if denominator <= f64::EPSILON {
        0.0
    } else {
        cov / denominator
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_downsampler_averages_and_mixes() {
        let mut downsampler = Downsampler::new(44_100, 2);
        assert_eq!(downsampler.factor, 4);
        let mut out = Vec::new();
        downsampler.push(&[1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0], |s| out.push(s));
        assert_eq!(out, [0.5]);
    }

    #[test]
    fn pitch_classes_sit_on_the_notes() {
        let detector = KeyDetector::new(44_100, 1);
        let bin_hz = detector.downsampler.rate / FRAME as f64;
        let class_at = |hz: f64| detector.classes[(hz / bin_hz).round() as usize];
        assert_eq!(class_at(440.0), Some(9), "A4");
        assert_eq!(class_at(261.63), Some(0), "C4");
        assert_eq!(class_at(50.0), None, "below the range");
        assert_eq!(class_at(5_000.0), None, "above the range");
    }

    #[test]
    fn correlation_of_a_vector_with_itself_is_one() {
        assert!((pearson(&MAJOR_PROFILE, &MAJOR_PROFILE) - 1.0).abs() < 1e-12);
        assert_eq!(pearson(&[1.0; 12], &MAJOR_PROFILE), 0.0);
    }
}
