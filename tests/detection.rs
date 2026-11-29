//! Key detection on synthetic cadences whose key is known.

#![cfg(feature = "detect")]

use std::f64::consts::PI;

use musical_key::{KeyDetector, KeyEstimate, KeyNotation, Mode, MusicalKey, Profile};

/// Chords as MIDI note numbers, each `seconds` long, played four times over, in stereo at
/// `rate`. Every note is a tone with two weaker harmonics, faded in and out to avoid clicks.
fn cadence(chords: &[&[u8]], seconds: f64, rate: u32) -> Vec<f32> {
    tuned_cadence(chords, seconds, rate, 440.0)
}

/// [`cadence`] with A4 at `a4` Hz.
fn tuned_cadence(chords: &[&[u8]], seconds: f64, rate: u32, a4: f64) -> Vec<f32> {
    let per_chord = (seconds * f64::from(rate)) as usize;
    let mut out = Vec::new();
    for _ in 0..4 {
        for chord in chords {
            for n in 0..per_chord {
                let t = n as f64 / f64::from(rate);
                let fade = (n.min(per_chord - n) as f64 / 400.0).min(1.0);
                let sample: f64 = chord
                    .iter()
                    .map(|&note| {
                        let hz = a4 * 2f64.powf((f64::from(note) - 69.0) / 12.0);
                        (1..=3)
                            .map(|h| (2.0 * PI * hz * f64::from(h) * t).sin() / f64::from(h * h))
                            .sum::<f64>()
                    })
                    .sum();
                let sample = (sample * 0.1 * fade) as f32;
                out.extend([sample, sample]);
            }
        }
    }
    out
}

/// Feeds `samples` in decoder-sized packets and returns the estimate.
fn detect(samples: &[f32], rate: u32) -> Option<KeyEstimate> {
    let mut detector = KeyDetector::new(rate, 2);
    for packet in samples.chunks(4096) {
        detector.process(packet);
    }
    detector.finish()
}

/// C – F – G – C, the bass an octave below.
const C_MAJOR: [&[u8]; 4] = [
    &[48, 60, 64, 67],
    &[53, 65, 69, 72],
    &[55, 67, 71, 74],
    &[48, 60, 64, 67],
];

/// Am – Dm – E – Am, with the raised seventh (G♯) of harmonic minor.
const A_MINOR: [&[u8]; 4] = [
    &[45, 57, 60, 64],
    &[50, 62, 65, 69],
    &[52, 64, 68, 71],
    &[45, 57, 60, 64],
];

#[test]
fn a_major_cadence_gives_its_key() {
    let found = detect(&cadence(&C_MAJOR, 2.0, 44_100), 44_100).unwrap();
    assert_eq!(
        found.key.label(KeyNotation::Standard),
        "C major",
        "{found:?}"
    );
    assert!(found.confidence > 0.0);
}

#[test]
fn a_minor_cadence_gives_its_key() {
    let found = detect(&cadence(&A_MINOR, 2.0, 48_000), 48_000).unwrap();
    assert_eq!(found.key.label(KeyNotation::Camelot), "8A", "{found:?}");
}

#[test]
fn a_transposed_cadence_gives_the_transposed_key() {
    for shift in 1..12u8 {
        let chords: Vec<Vec<u8>> = C_MAJOR
            .iter()
            .map(|chord| chord.iter().map(|note| note + shift).collect())
            .collect();
        let chords: Vec<&[u8]> = chords.iter().map(Vec::as_slice).collect();
        let found = detect(&cadence(&chords, 1.0, 44_100), 44_100).unwrap();
        assert_eq!(
            (found.key.tonic(), found.key.mode()),
            (shift, Mode::Major),
            "{found:?}"
        );
    }
}

#[test]
fn silence_and_short_audio_have_no_key() {
    assert_eq!(detect(&vec![0.0; 44_100 * 2 * 20], 44_100), None);
    let short: [&[u8]; 1] = [&[60, 64, 67]];
    assert_eq!(detect(&cadence(&short, 1.0, 44_100), 44_100), None);
}

#[test]
fn harmony_is_relative_to_the_key() {
    let mut detector = KeyDetector::new(44_100, 2);
    detector.process(&cadence(&A_MINOR, 2.0, 44_100));
    let harmony = detector.finish_harmony().unwrap();
    assert_eq!(harmony.estimate.key.label(KeyNotation::Standard), "A minor");
    // The tonic is the strongest pitch class of a cadence that starts and ends on it.
    let strongest = (0..12)
        .max_by(|&a, &b| harmony.profile[a].total_cmp(&harmony.profile[b]))
        .unwrap();
    assert_eq!(strongest, 0, "{:?}", harmony.profile);
    assert!(harmony.major_bias < 0.0, "{}", harmony.major_bias);
}

/// Feeds `samples` to `detector` in decoder-sized packets.
fn feed(mut detector: KeyDetector, samples: &[f32]) -> KeyDetector {
    for packet in samples.chunks(4096) {
        detector.process(packet);
    }
    detector
}

#[test]
fn every_profile_reads_a_plain_cadence() {
    let major = cadence(&C_MAJOR, 1.0, 44_100);
    let minor = cadence(&A_MINOR, 1.0, 44_100);
    for profile in [
        Profile::KrumhanslKessler,
        Profile::TemperleyKostkaPayne,
        Profile::BellmanBudge,
    ] {
        let found = |samples: &[f32]| {
            feed(KeyDetector::new(44_100, 2).with_profile(profile), samples)
                .finish()
                .map(|e| e.key.to_string())
        };
        assert_eq!(found(&major).as_deref(), Some("C major"), "{profile:?}");
        if profile != Profile::TemperleyKostkaPayne {
            assert_eq!(found(&minor).as_deref(), Some("A minor"), "{profile:?}");
        }
    }
}

#[test]
fn the_default_profile_is_krumhansl_kessler() {
    let samples = cadence(&A_MINOR, 1.0, 44_100);
    let plain = feed(KeyDetector::new(44_100, 2), &samples).finish_harmony();
    let explicit = feed(
        KeyDetector::new(44_100, 2).with_profile(Profile::KrumhanslKessler),
        &samples,
    )
    .finish_harmony();
    assert_eq!(plain, explicit);
}

#[test]
fn the_tuning_is_read_in_cents() {
    for (a4, cents) in [(440.0, 0.0), (432.0, -31.77), (442.0, 7.85), (446.0, 23.45)] {
        let samples = tuned_cadence(&C_MAJOR, 1.0, 44_100, a4);
        let found = feed(KeyDetector::new(44_100, 2), &samples)
            .tuning()
            .unwrap();
        assert!(
            (found - cents).abs() < 3.0,
            "A = {a4} Hz: {found} cents, not {cents}"
        );
    }
    assert_eq!(KeyDetector::new(44_100, 2).tuning(), None);
}

#[test]
fn a_key_change_shows_in_the_timeline() {
    let rate = 44_100;
    // 16 s of C major, then the same cadence a major third down (A♭ major).
    let mut samples = cadence(&C_MAJOR, 1.0, rate);
    let lowered: Vec<Vec<u8>> = C_MAJOR
        .iter()
        .map(|c| c.iter().map(|n| n - 4).collect())
        .collect();
    let lowered: Vec<&[u8]> = lowered.iter().map(Vec::as_slice).collect();
    samples.extend(cadence(&lowered, 1.0, rate));

    let segments = feed(KeyDetector::new(rate, 2).with_timeline(8.0), &samples).finish_timeline();
    let keys: Vec<String> = segments
        .iter()
        .map(|s| s.estimate.key.to_string())
        .collect();
    assert_eq!(
        keys,
        ["C major", "A♭ major"].map(|k| k.parse::<MusicalKey>().unwrap().to_string()),
        "{segments:?}"
    );
    assert_eq!(segments[0].start, 0.0);
    assert!((segments[0].end - 16.0).abs() < 1.0, "{segments:?}");
    assert_eq!(segments[0].end, segments[1].start);
    assert!((segments[1].end - 32.0).abs() < 0.5, "{segments:?}");

    // Without a timeline the whole recording is one segment with the overall key.
    let detector = feed(KeyDetector::new(rate, 2), &samples);
    let whole = detector.finish_timeline();
    assert_eq!(whole.len(), 1);
    assert_eq!(whole[0].start, 0.0);
    assert!(feed(KeyDetector::new(rate, 2), &samples[..rate as usize])
        .finish_timeline()
        .is_empty());
}
