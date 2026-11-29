//! Key detection speed, as a multiple of real time, and the cost of parsing key names.
//!
//! ```text
//! cargo bench --bench throughput
//! ```
//!
//! A plain timing loop rather than a benchmark framework keeps the dependencies to the FFT;
//! each case runs a few times and the fastest run counts.

use std::f32::consts::TAU;
use std::hint::black_box;
use std::time::{Duration, Instant};

use musical_key::{KeyDetector, MusicalKey};

/// Seconds of audio per run.
const SECONDS: u32 = 30;
/// Runs per case; the fastest counts.
const RUNS: usize = 7;

fn fastest(mut run: impl FnMut()) -> Duration {
    (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed()
        })
        .min()
        .unwrap_or_default()
}

/// Interleaved stereo: an A minor triad with a little noise, so every stage does real work.
fn music(rate: u32) -> Vec<f32> {
    let mut noise = 0x2545_f491_u32;
    (0..rate * SECONDS)
        .flat_map(|n| {
            let t = n as f32 / rate as f32;
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            let hiss = (noise as f32 / u32::MAX as f32 - 0.5) * 0.01;
            let s: f32 = [220.0f32, 261.63, 329.63]
                .iter()
                .map(|hz| (TAU * hz * t).sin() * 0.2)
                .sum::<f32>()
                + hiss;
            [s, s]
        })
        .collect()
}

fn main() {
    println!("{SECONDS} s of stereo per run, fastest of {RUNS}");
    for rate in [44_100, 48_000, 96_000, 192_000] {
        let samples = music(rate);
        let time = fastest(|| {
            let mut detector = KeyDetector::new(rate, 2);
            for packet in samples.chunks(4096) {
                detector.process(packet);
            }
            black_box(detector.finish());
        });
        println!(
            "detect {:>6} Hz  {:>6.0}× real time",
            rate,
            f64::from(SECONDS) / time.as_secs_f64()
        );
    }

    let names = ["Am", "8A", "F# major", "ebm", "1d", "C♯ min", "12B", "Bb"];
    let rounds = 100_000;
    let time = fastest(|| {
        for _ in 0..rounds {
            for name in names {
                black_box(MusicalKey::parse(black_box(name)));
            }
        }
    });
    let per_parse = time.as_nanos() as f64 / f64::from(rounds) / names.len() as f64;
    println!("parse           {per_parse:>6.0} ns per name");
}
