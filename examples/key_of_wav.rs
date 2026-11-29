//! Prints the key of a WAV file (16-bit integer or 32-bit float samples).
//!
//! ```text
//! cargo run --release --example key_of_wav -- song.wav
//! ```

use std::error::Error;
use std::fs;

use musical_key::{KeyDetector, KeyNotation};

/// The format of a WAV file and its samples as floats.
struct Wav {
    rate: u32,
    channels: usize,
    samples: Vec<f32>,
}

/// Walks the RIFF chunks for `fmt ` and `data`.
fn read_wav(file: &[u8]) -> Result<Wav, Box<dyn Error>> {
    if file.get(0..4) != Some(b"RIFF") || file.get(8..12) != Some(b"WAVE") {
        return Err("not a WAV file".into());
    }
    let mut format = None;
    let mut at = 12;
    while let Some(header) = file.get(at..at + 8) {
        let size = u32::from_le_bytes(header[4..8].try_into()?) as usize;
        let body = file.get(at + 8..at + 8 + size).ok_or("truncated chunk")?;
        match &header[0..4] {
            b"fmt " => {
                let tag = u16::from_le_bytes(body[0..2].try_into()?);
                let channels = usize::from(u16::from_le_bytes(body[2..4].try_into()?));
                let rate = u32::from_le_bytes(body[4..8].try_into()?);
                let bits = u16::from_le_bytes(body[14..16].try_into()?);
                format = Some((tag, channels, rate, bits));
            }
            b"data" => {
                let (tag, channels, rate, bits) = format.ok_or("data before fmt")?;
                let samples = match (tag, bits) {
                    (1, 16) => body
                        .chunks_exact(2)
                        .map(|s| f32::from(i16::from_le_bytes([s[0], s[1]])) / 32_768.0)
                        .collect(),
                    (3, 32) => body
                        .chunks_exact(4)
                        .map(|s| f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
                        .collect(),
                    _ => return Err(format!("unsupported format {tag}, {bits} bits").into()),
                };
                return Ok(Wav {
                    rate,
                    channels,
                    samples,
                });
            }
            _ => {}
        }
        // Chunks are padded to an even size.
        at += 8 + size + size % 2;
    }
    Err("no data chunk".into())
}

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("usage: key_of_wav <file.wav>")?;
    let wav = read_wav(&fs::read(path)?)?;
    let mut detector = KeyDetector::new(wav.rate, wav.channels);
    // A decoder would hand over packets as they come; the detector takes any size.
    for packet in wav.samples.chunks(4096 * wav.channels) {
        detector.process(packet);
    }
    match detector.finish() {
        Some(estimate) => println!(
            "{} ({}), confidence {:.2}",
            estimate.key.label(KeyNotation::Standard),
            estimate.key.label(KeyNotation::Camelot),
            estimate.confidence
        ),
        None => println!("no key: the file is too short or silent"),
    }
    Ok(())
}
