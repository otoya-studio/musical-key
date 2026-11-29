# musical-key

key detection from audio

the 24 major and minor keys as a Rust type, in standard, Camelot and Open Key notation

```rust
use musical_key::{KeyNotation, MusicalKey};

fn main() -> Result<(), musical_key::ParseKeyError> {
    let key: MusicalKey = "Ebm".parse()?;
    assert_eq!(key.label(KeyNotation::Camelot), "2A");
    assert_eq!(key.label(KeyNotation::OpenKey), "7m");
    assert_eq!(key.relative().to_string(), "F# major");

    let next: MusicalKey = "3A".parse()?;
    assert!(key.mixes_with(next));
    Ok(())
}
```

## Keys and notations

`MusicalKey` is a small `Copy` type: a tonic (0 = C to 11 = B) and a `Mode`.


| Notation | A minor | C major | E♭ major |
|---|---|---|---|
| `Camelot` | 8A | 8B | 5B |
| `Standard` | A minor | C major | Eb major |
| `OpenKey` | 1m | 1d | 10d |
| `Short` | Am | C | Eb |

`label` writes the usual ASCII names

`spell` takes a `Spelling` for sharps or flats throughout and for `♯` and `♭`:

```rust
use musical_key::{Accidentals, KeyNotation, Mode, MusicalKey, Spelling};

let key = MusicalKey::new(3, Mode::Major);
let flats = Spelling { accidentals: Accidentals::Flats, unicode: true };
assert_eq!(key.spell(KeyNotation::Standard, flats), "E♭ major");
```

`parse` (and `FromStr`) reads all four, and the spellings found in the key tags of music
files: `Am`, `A min`, `A moll`, `F#`, `F♯ major`, `Gb`, `Bbm`, `8A`, `08a`, `1m`

ignores case and surrounding space, allocates nothing, and returns `None` for anything it does not
recognise

## Relations

```rust
use musical_key::{KeyNotation, MusicalKey};

let key: MusicalKey = "8A".parse().unwrap(); // A minor
assert_eq!(key.relative().to_string(), "C major");
assert_eq!(key.parallel().to_string(), "A major");
assert_eq!(key.transpose(2).to_string(), "B minor"); // a track pitched up a whole tone
assert_eq!(key.camelot_step(2).label(KeyNotation::Camelot), "10A");
assert!(key.compatible().contains(&"7A".parse().unwrap()));
```

`compatible` lists the key, its relative and its neighbours on the Camelot wheel

## Detection

feature `detect`, on by default

`KeyDetector` reads the key of a recording from its samples:

```rust
use musical_key::KeyDetector;

fn print_key(packets: &[Vec<f32>]) {
    let mut detector = KeyDetector::new(44_100, 2);
    for packet in packets {
        detector.process(packet); // interleaved f32, in packets of any size
    }
    match detector.finish() {
        Some(estimate) => println!("{} ({:.2})", estimate.key, estimate.confidence),
        None => println!("too short or silent"),
    }
}
```

a chromagram of the whole recording, the energy in each of the 12 pitch classes, correlated with the 24 rotations of their major
and minor key profiles. 

It needs at least 8 seconds of audio and reads music with a clear tonal centre well

On its own it has no notion of modulation, so a piece that changes key gets the key it spends the most energy in (see the timeline below), 
and the relative keys (C major and A minor share every note) are its most common confusion

`finish_harmony` returns the chromagram itself


## Example

```text
cargo run --release --example key_of_wav -- song.wav
```

## Minimum Rust version

1.87

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion
in this crate by you, as defined in the Apache-2.0 license, shall be dual licensed as above,
without any additional terms or conditions.
