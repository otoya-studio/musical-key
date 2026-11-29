//! Properties for any input: the parser never panics, and every name the crate writes it also
//! reads back. A small seeded generator keeps the runs reproducible without a dependency.

use musical_key::{Accidentals, KeyNotation, MusicalKey, Spelling};

/// xorshift64*: enough randomness for test data, the same on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[(self.next() % items.len() as u64) as usize]
    }
}

#[test]
fn the_parser_never_panics() {
    // Characters the parser looks at, some it must reject, and multi-byte ones that would
    // break careless slicing.
    let alphabet = [
        'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'm', 'A', 'B', 'M', 'D', '#', '♯', '♭', ' ', '0',
        '1', '2', '8', '9', 'j', 'o', 'r', 'n', 'i', 'u', 'l', 'é', 'ß', '音', '\t', '-',
    ];
    let mut rng = Rng(0x5eed);
    for _ in 0..200_000 {
        let len = (rng.next() % 12) as usize;
        let text: String = (0..len).map(|_| rng.pick(&alphabet)).collect();
        if let Some(key) = MusicalKey::parse(&text) {
            // Whatever it accepts is a real key that survives a round trip.
            assert_eq!(
                MusicalKey::parse(&key.label(KeyNotation::Camelot)),
                Some(key),
                "{text:?}"
            );
        }
    }
}

#[test]
fn every_written_name_reads_back() {
    let notations = [
        KeyNotation::Camelot,
        KeyNotation::Standard,
        KeyNotation::OpenKey,
        KeyNotation::Short,
    ];
    for key in MusicalKey::all() {
        for notation in notations {
            for accidentals in [Accidentals::Usual, Accidentals::Sharps, Accidentals::Flats] {
                for unicode in [false, true] {
                    let text = key.spell(
                        notation,
                        Spelling {
                            accidentals,
                            unicode,
                        },
                    );
                    for variant in [text.clone(), text.to_lowercase(), text.to_uppercase()] {
                        assert_eq!(
                            MusicalKey::parse(&format!("  {variant} ")),
                            Some(key),
                            "{variant}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn the_types_can_move_to_other_threads() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<MusicalKey>();
    assert_send_sync::<musical_key::ParseKeyError>();
    #[cfg(feature = "detect")]
    assert_send_sync::<musical_key::KeyDetector>();
    #[cfg(feature = "detect")]
    assert_send_sync::<musical_key::KeySegment>();
}
