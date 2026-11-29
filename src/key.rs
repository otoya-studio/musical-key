//! The [`MusicalKey`] type, its notations and the relations between keys.

use alloc::format;
use alloc::string::String;
use core::fmt;
use core::str::FromStr;

/// Major or minor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Mode {
    /// A major key.
    Major,
    /// A (natural) minor key.
    Minor,
}

/// A key: a tonic and a mode.
///
/// The 24 keys are also numbered 0 to 23 ([`index`](Self::index)): 0-11 are the major keys on
/// C, C♯ … B, and 12-23 the minor keys in the same order. That number is a compact form for
/// storage; [`label`](Self::label) shows a key in one of the usual [`KeyNotation`]s and
/// [`parse`](Self::parse) reads them back.
///
/// ```
/// use musical_key::{KeyNotation, Mode, MusicalKey};
///
/// let a_minor = MusicalKey::new(9, Mode::Minor);
/// assert_eq!(a_minor.label(KeyNotation::Camelot), "8A");
/// assert_eq!(a_minor.label(KeyNotation::OpenKey), "1m");
/// assert_eq!(a_minor.label(KeyNotation::Short), "Am");
/// assert_eq!(a_minor.to_string(), "A minor");
/// assert_eq!(MusicalKey::parse("Am"), Some(a_minor));
/// assert!(a_minor.mixes_with(MusicalKey::new(0, Mode::Major)));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MusicalKey {
    // Field order makes the derived `Ord` the order of `index`.
    mode: Mode,
    tonic: u8,
}

/// How a key is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum KeyNotation {
    /// The Camelot wheel: `8B` for C major, `8A` for A minor. The default, as most DJ
    /// software shows it.
    #[default]
    Camelot,
    /// Letter names: `C major`, `A minor`.
    Standard,
    /// Open Key: `1d` for C major, `1m` for A minor.
    OpenKey,
    /// Letter names in the short form of DJ software and lead sheets: `C`, `Am`.
    Short,
}

/// Which accidental names a tonic that lies between two letters (C♯ or D♭).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Accidentals {
    /// The name with the simpler key signature: D♭ major (5 flats) rather than C♯ major (7
    /// sharps), C♯ minor (4 sharps) rather than D♭ minor (8 flats). F♯ (6 sharps) and G♭
    /// (6 flats) tie; F♯ is used. This is what DJ software shows.
    #[default]
    Usual,
    /// Always a sharp: C♯, D♯, F♯, G♯, A♯.
    Sharps,
    /// Always a flat: D♭, E♭, G♭, A♭, B♭.
    Flats,
}

/// How [`MusicalKey::spell`] writes the letter names of [`KeyNotation::Standard`] and
/// [`KeyNotation::Short`]. The wheel notations have no letter names and ignore it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Spelling {
    /// Sharps, flats or the usual choice.
    pub accidentals: Accidentals,
    /// `♯` and `♭` instead of `#` and `b`.
    pub unicode: bool,
}

/// The error [`MusicalKey::from_str`] returns for text that names no key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseKeyError;

impl fmt::Display for ParseKeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a musical key in standard, short, Camelot or Open Key notation")
    }
}

impl core::error::Error for ParseKeyError {}

/// The letter of each pitch class, and whether it carries an accidental (`true`: the letter
/// names the pitch class below; with flats, the letter above).
const SHARP_LETTERS: [(char, bool); 12] = [
    ('C', false),
    ('C', true),
    ('D', false),
    ('D', true),
    ('E', false),
    ('F', false),
    ('F', true),
    ('G', false),
    ('G', true),
    ('A', false),
    ('A', true),
    ('B', false),
];
const FLAT_LETTERS: [(char, bool); 12] = [
    ('C', false),
    ('D', true),
    ('D', false),
    ('E', true),
    ('E', false),
    ('F', false),
    ('G', true),
    ('G', false),
    ('A', true),
    ('A', false),
    ('B', true),
    ('B', false),
];

impl MusicalKey {
    /// The key on `tonic` (a pitch class, 0 = C … 11 = B, taken modulo 12) in `mode`.
    #[must_use]
    pub const fn new(tonic: u8, mode: Mode) -> Self {
        Self {
            tonic: tonic % 12,
            mode,
        }
    }

    /// All 24 keys in the order of [`index`](Self::index).
    pub fn all() -> impl Iterator<Item = Self> {
        (0..24).filter_map(Self::from_index)
    }

    /// The key numbered `index` (0-11 major, 12-23 minor, each on C … B); `None` above 23.
    #[must_use]
    pub const fn from_index(index: u8) -> Option<Self> {
        if index >= 24 {
            return None;
        }
        let mode = if index >= 12 {
            Mode::Minor
        } else {
            Mode::Major
        };
        Some(Self::new(index % 12, mode))
    }

    /// The key's number, 0-23.
    #[must_use]
    pub const fn index(self) -> u8 {
        match self.mode {
            Mode::Major => self.tonic,
            Mode::Minor => self.tonic + 12,
        }
    }

    /// The pitch class of the tonic, 0 = C … 11 = B.
    #[must_use]
    pub const fn tonic(self) -> u8 {
        self.tonic
    }

    /// Major or minor.
    #[must_use]
    pub const fn mode(self) -> Mode {
        self.mode
    }

    /// Whether the key is minor.
    #[must_use]
    pub const fn is_minor(self) -> bool {
        matches!(self.mode, Mode::Minor)
    }

    /// The relative key: the minor key with the same notes as a major key, and back
    /// (C major ↔ A minor).
    #[must_use]
    pub const fn relative(self) -> Self {
        match self.mode {
            Mode::Major => Self::new(self.tonic + 9, Mode::Minor),
            Mode::Minor => Self::new(self.tonic + 3, Mode::Major),
        }
    }

    /// The parallel key: the same tonic in the other mode (C major ↔ C minor).
    #[must_use]
    pub const fn parallel(self) -> Self {
        match self.mode {
            Mode::Major => Self::new(self.tonic, Mode::Minor),
            Mode::Minor => Self::new(self.tonic, Mode::Major),
        }
    }

    /// The key `semitones` higher (lower if negative), in the same mode: what playing a
    /// track faster or slower by that interval does to its key.
    ///
    /// ```
    /// # use musical_key::{Mode, MusicalKey};
    /// let a_minor = MusicalKey::new(9, Mode::Minor);
    /// assert_eq!(a_minor.transpose(2).to_string(), "B minor");
    /// assert_eq!(a_minor.transpose(-10), a_minor.transpose(2));
    /// ```
    #[must_use]
    pub const fn transpose(self, semitones: i32) -> Self {
        // Reduced first, so no number of semitones can overflow.
        let shift = semitones.rem_euclid(12) as u8;
        Self::new(self.tonic + shift, self.mode)
    }

    /// The key's number on the Camelot wheel, 1-12. C major and A minor are 8; each step
    /// clockwise is a fifth up.
    #[must_use]
    pub const fn camelot_number(self) -> u8 {
        let major_tonic = match self.mode {
            Mode::Major => self.tonic,
            Mode::Minor => self.relative().tonic,
        };
        // A fifth is 7 semitones, and 7 · 7 ≡ 1 (mod 12): multiplying by 7 turns semitones
        // into steps around the circle of fifths.
        (major_tonic * 7 % 12 + 7) % 12 + 1
    }

    /// The key `steps` places clockwise on the Camelot wheel (counter-clockwise if negative),
    /// in the same mode. One step is a fifth up; two steps, a whole tone up, is the "energy
    /// boost" DJs use to lift a set.
    ///
    /// ```
    /// # use musical_key::{KeyNotation, MusicalKey};
    /// let key: MusicalKey = "8A".parse().unwrap();
    /// assert_eq!(key.camelot_step(2).label(KeyNotation::Camelot), "10A");
    /// assert_eq!(key.camelot_step(-1).label(KeyNotation::Camelot), "7A");
    /// ```
    #[must_use]
    pub const fn camelot_step(self, steps: i32) -> Self {
        // A step is a fifth, 7 semitones.
        self.transpose(steps.rem_euclid(12) * 7)
    }

    /// The keys that mix with this one without a clash, as [`mixes_with`](Self::mixes_with)
    /// defines them: the key itself, its relative key, and the neighbours a step either way
    /// on the wheel.
    #[must_use]
    pub const fn compatible(self) -> [Self; 4] {
        [
            self,
            self.relative(),
            self.camelot_step(1),
            self.camelot_step(-1),
        ]
    }

    /// Whether `other` follows this key in a DJ mix without a clash: the same key, its
    /// relative key (same Camelot number), or one step either way on the wheel in the same
    /// mode.
    #[must_use]
    pub const fn mixes_with(self, other: Self) -> bool {
        let (a, b) = (self.camelot_number(), other.camelot_number());
        let steps = (12 + a - b) % 12;
        let steps = if steps > 6 { 12 - steps } else { steps };
        steps == 0 || (steps == 1 && self.is_minor() == other.is_minor())
    }

    /// The key written in `notation`, with the usual ASCII spelling (`Eb major`, `F#m`).
    #[must_use]
    pub fn label(self, notation: KeyNotation) -> String {
        self.spell(notation, Spelling::default())
    }

    /// The key written in `notation`, its letter names spelled as `spelling` says.
    ///
    /// ```
    /// # use musical_key::{Accidentals, KeyNotation, Mode, MusicalKey, Spelling};
    /// let key = MusicalKey::new(1, Mode::Major);
    /// assert_eq!(key.label(KeyNotation::Standard), "Db major");
    /// let sharps = Spelling { accidentals: Accidentals::Sharps, unicode: true };
    /// assert_eq!(key.spell(KeyNotation::Standard, sharps), "C♯ major");
    /// assert_eq!(key.spell(KeyNotation::Short, sharps), "C♯");
    /// ```
    #[must_use]
    pub fn spell(self, notation: KeyNotation, spelling: Spelling) -> String {
        let camelot = self.camelot_number();
        let minor = self.is_minor();
        match notation {
            KeyNotation::Camelot => format!("{camelot}{}", if minor { 'A' } else { 'B' }),
            KeyNotation::OpenKey => {
                format!(
                    "{}{}",
                    (camelot + 4) % 12 + 1,
                    if minor { 'm' } else { 'd' }
                )
            }
            KeyNotation::Standard => {
                let mode = if minor { "minor" } else { "major" };
                format!("{} {mode}", self.tonic_name(spelling))
            }
            KeyNotation::Short => {
                format!(
                    "{}{}",
                    self.tonic_name(spelling),
                    if minor { "m" } else { "" }
                )
            }
        }
    }

    /// The letter name of the tonic (`C`, `F#`, `E♭`).
    fn tonic_name(self, spelling: Spelling) -> String {
        let flats = match spelling.accidentals {
            Accidentals::Sharps => false,
            Accidentals::Flats => true,
            // Flat keys on the wheel: F, B♭ … G♭ major and D, G … E♭ minor; C♯ and F♯ stay
            // sharp, the other black keys are flat in major and sharp in minor.
            Accidentals::Usual => match self.mode {
                Mode::Major => matches!(self.tonic, 1 | 3 | 8 | 10),
                Mode::Minor => matches!(self.tonic, 3 | 10),
            },
        };
        let letters = if flats { &FLAT_LETTERS } else { &SHARP_LETTERS };
        let (letter, altered) = letters[usize::from(self.tonic)];
        let sign = match (altered, flats, spelling.unicode) {
            (false, _, _) => "",
            (true, false, false) => "#",
            (true, false, true) => "♯",
            (true, true, false) => "b",
            (true, true, true) => "♭",
        };
        format!("{letter}{sign}")
    }

    /// Reads a key in any of the usual spellings, ignoring case and surrounding space:
    ///
    /// - letter names: `A`, `Am`, `A minor`, `F#`, `Ebm`, `Bb major`, `C♯ min`, and the German
    ///   `dur` and `moll`;
    /// - Camelot: `8A`, `12B`;
    /// - Open Key: `1m`, `6d`.
    ///
    /// This covers the key tags music files carry (ID3 `TKEY`, Vorbis `INITIALKEY`). Anything
    /// else gives `None`, including the ID3 value `o` for music without a key. Parsing does
    /// not allocate.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let digits = text.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            return Self::parse_wheel(&text[..digits], text[digits..].trim());
        }
        Self::parse_letter(text)
    }

    /// Camelot (`8A`) or Open Key (`1m`): a number 1–12 and one letter.
    fn parse_wheel(number: &str, letter: &str) -> Option<Self> {
        let number: u8 = number.parse().ok().filter(|n| (1..=12).contains(n))?;
        let mut letters = letter.chars();
        let (Some(letter), None) = (letters.next(), letters.next()) else {
            return None;
        };
        let (camelot, mode) = match letter.to_ascii_lowercase() {
            'a' => (number, Mode::Minor),
            'b' => (number, Mode::Major),
            // Open Key is the Camelot wheel turned by seven steps.
            'm' => ((number + 6) % 12 + 1, Mode::Minor),
            'd' => ((number + 6) % 12 + 1, Mode::Major),
            _ => return None,
        };
        (0..12)
            .map(|tonic| Self::new(tonic, mode))
            .find(|key| key.camelot_number() == camelot)
    }

    /// A letter name, an optional accidental and an optional mode (`ebm`, `f# major`).
    fn parse_letter(text: &str) -> Option<Self> {
        let mut chars = text.chars();
        let natural: i8 = match chars.next()?.to_ascii_lowercase() {
            'c' => 0,
            'd' => 2,
            'e' => 4,
            'f' => 5,
            'g' => 7,
            'a' => 9,
            'b' => 11,
            _ => return None,
        };
        let rest = chars.as_str();
        let (shift, rest) = if let Some(rest) = rest.strip_prefix(['#', '♯']) {
            (1, rest)
        } else if let Some(rest) = rest.strip_prefix(['♭', 'b', 'B']) {
            // A "b" after the letter is a flat ("bb", "ebm"): no mode word starts with "b".
            (-1, rest)
        } else {
            (0, rest)
        };
        let word = rest.trim();
        let is = |name: &str| word.eq_ignore_ascii_case(name);
        let mode = if ["", "maj", "major", "dur"].into_iter().any(is) {
            Mode::Major
        } else if ["m", "min", "minor", "moll"].into_iter().any(is) {
            Mode::Minor
        } else {
            return None;
        };
        let tonic = (natural + shift).rem_euclid(12);
        Some(Self::new(tonic.unsigned_abs(), mode))
    }
}

impl FromStr for MusicalKey {
    type Err = ParseKeyError;

    /// As [`MusicalKey::parse`].
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text).ok_or(ParseKeyError)
    }
}

impl fmt::Display for MusicalKey {
    /// The standard notation, `A minor`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label(KeyNotation::Standard))
    }
}

#[cfg(feature = "serde")]
mod serde_impl {
    //! Keys serialize as their standard name (`"A minor"`) and deserialize from any spelling
    //! [`MusicalKey::parse`] reads; modes are `"major"` and `"minor"`.

    use super::{fmt, KeyNotation, Mode, MusicalKey};
    use serde::de::{self, Visitor};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    impl Serialize for MusicalKey {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.serialize_str(&self.label(KeyNotation::Standard))
        }
    }

    impl<'de> Deserialize<'de> for MusicalKey {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            struct KeyVisitor;

            impl Visitor<'_> for KeyVisitor {
                type Value = MusicalKey;

                fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str("a musical key such as \"A minor\", \"Am\" or \"8A\"")
                }

                fn visit_str<E: de::Error>(self, text: &str) -> Result<MusicalKey, E> {
                    MusicalKey::parse(text)
                        .ok_or_else(|| E::invalid_value(de::Unexpected::Str(text), &self))
                }
            }

            deserializer.deserialize_str(KeyVisitor)
        }
    }

    impl Serialize for Mode {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.serialize_str(match self {
                Mode::Major => "major",
                Mode::Minor => "minor",
            })
        }
    }

    impl<'de> Deserialize<'de> for Mode {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            struct ModeVisitor;

            impl Visitor<'_> for ModeVisitor {
                type Value = Mode;

                fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str("\"major\" or \"minor\"")
                }

                fn visit_str<E: de::Error>(self, text: &str) -> Result<Mode, E> {
                    match text {
                        "major" => Ok(Mode::Major),
                        "minor" => Ok(Mode::Minor),
                        _ => Err(E::invalid_value(de::Unexpected::Str(text), &self)),
                    }
                }
            }

            deserializer.deserialize_str(ModeVisitor)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn major(tonic: u8) -> MusicalKey {
        MusicalKey::new(tonic, Mode::Major)
    }

    const fn minor(tonic: u8) -> MusicalKey {
        MusicalKey::new(tonic, Mode::Minor)
    }

    #[test]
    fn the_three_notations_name_the_wheel() {
        let cases = [
            (major(0), "8B", "C major", "1d"),
            (minor(9), "8A", "A minor", "1m"),
            (major(7), "9B", "G major", "2d"),
            (major(5), "7B", "F major", "12d"),
            (major(11), "1B", "B major", "6d"),
            (minor(0), "5A", "C minor", "10m"),
            (minor(8), "1A", "G# minor", "6m"),
            (major(3), "5B", "Eb major", "10d"),
        ];
        for (key, camelot, standard, open) in cases {
            assert_eq!(key.label(KeyNotation::Camelot), camelot);
            assert_eq!(key.label(KeyNotation::Standard), standard);
            assert_eq!(key.label(KeyNotation::OpenKey), open);
        }
    }

    #[test]
    fn every_key_round_trips_through_its_index_and_every_notation() {
        for index in 0..24 {
            let key = MusicalKey::from_index(index).unwrap();
            assert_eq!(key.index(), index);
            for notation in [
                KeyNotation::Camelot,
                KeyNotation::Standard,
                KeyNotation::OpenKey,
                KeyNotation::Short,
            ] {
                assert_eq!(key.label(notation).parse(), Ok(key), "{key}");
                for accidentals in [Accidentals::Usual, Accidentals::Sharps, Accidentals::Flats] {
                    for unicode in [false, true] {
                        let spelling = Spelling {
                            accidentals,
                            unicode,
                        };
                        let text = key.spell(notation, spelling);
                        assert_eq!(text.parse(), Ok(key), "{text}");
                    }
                }
            }
        }
        assert_eq!(MusicalKey::from_index(24), None);
    }

    #[test]
    fn key_tags_are_read_in_their_usual_spellings() {
        let cases = [
            ("Am", minor(9)),
            ("ebm", minor(3)),
            ("F#", major(6)),
            ("C♯ min", minor(1)),
            ("Bb major", major(10)),
            ("bb", major(10)),
            ("b", major(11)),
            ("Cb", major(11)),
            ("A moll", minor(9)),
            (" 12a ", minor(1)),
            ("6M", minor(8)),
            ("EB", major(3)),
            ("F#M", minor(6)),
            ("c♯ MINOR", minor(1)),
            ("Abm", minor(8)),
        ];
        for (text, key) in cases {
            assert_eq!(MusicalKey::parse(text), Some(key), "{text}");
        }
        for nothing in [
            "", "o", "13A", "0B", "H", "8C", "C lydian", "1x", "8AB", "C##", "Cbb",
        ] {
            assert_eq!(MusicalKey::parse(nothing), None, "{nothing}");
        }
        assert_eq!("o".parse::<MusicalKey>(), Err(ParseKeyError));
    }

    #[test]
    fn relative_keys_share_their_camelot_number() {
        for tonic in 0..12 {
            let key = major(tonic);
            assert!(key.relative().is_minor());
            assert_eq!(key.relative().relative(), key);
            assert_eq!(key.camelot_number(), key.relative().camelot_number());
        }
        assert_eq!(major(0).relative(), minor(9));
    }

    #[test]
    fn keys_mix_with_their_neighbours_on_the_wheel() {
        let c_major = major(0);
        // Itself, its relative minor (8A), a fifth up and a fifth down (9B, 7B).
        for mixes in [c_major, minor(9), major(7), major(5)] {
            assert!(c_major.mixes_with(mixes), "{mixes}");
            assert!(mixes.mixes_with(c_major), "{mixes}");
        }
        // A neighbour's other mode (9A, E minor), two steps (10B, D major), a tritone (2B).
        for clashes in [minor(4), major(2), major(6)] {
            assert!(!c_major.mixes_with(clashes), "{clashes}");
        }
        // Across the seam between 12 and 1.
        assert!(major(11).mixes_with(major(6)), "1B and 2B");
        assert!(major(4).mixes_with(major(11)), "12B and 1B");
    }

    #[test]
    fn the_usual_spelling_follows_the_key_signature() {
        let names: Vec<String> = (0..12)
            .map(|t| major(t).label(KeyNotation::Short))
            .collect();
        assert_eq!(
            names,
            ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"]
        );
        let names: Vec<String> = (0..12)
            .map(|t| minor(t).label(KeyNotation::Short))
            .collect();
        assert_eq!(
            names,
            ["Cm", "C#m", "Dm", "Ebm", "Em", "Fm", "F#m", "Gm", "G#m", "Am", "Bbm", "Bm"]
        );
        let flats = Spelling {
            accidentals: Accidentals::Flats,
            unicode: true,
        };
        assert_eq!(minor(6).spell(KeyNotation::Standard, flats), "G♭ minor");
        assert_eq!(minor(6).spell(KeyNotation::Camelot, flats), "11A");
    }

    #[test]
    fn keys_move_by_semitones_and_around_the_wheel() {
        let a_minor = minor(9);
        assert_eq!(a_minor.transpose(3), minor(0));
        assert_eq!(a_minor.transpose(-9), minor(0));
        assert_eq!(a_minor.transpose(12), a_minor);
        assert_eq!(a_minor.transpose(i32::MAX), a_minor.transpose(7));
        assert_eq!(a_minor.transpose(i32::MIN), a_minor.transpose(4));
        for key in MusicalKey::all() {
            let number = i32::from(key.camelot_number());
            for steps in -13..=13 {
                let moved = key.camelot_step(steps);
                assert_eq!(moved.mode(), key.mode());
                assert_eq!(
                    i32::from(moved.camelot_number()),
                    (number - 1 + steps).rem_euclid(12) + 1,
                    "{key} {steps}"
                );
            }
            assert_eq!(key.parallel().parallel(), key);
            assert_ne!(key.parallel().mode(), key.mode());
        }
    }

    #[test]
    fn the_compatible_keys_are_the_ones_that_mix() {
        for key in MusicalKey::all() {
            let compatible = key.compatible();
            for other in MusicalKey::all() {
                assert_eq!(
                    key.mixes_with(other),
                    compatible.contains(&other),
                    "{key} {other}"
                );
            }
        }
    }

    #[test]
    fn keys_sort_by_their_index() {
        let mut keys: Vec<MusicalKey> = MusicalKey::all().collect();
        keys.reverse();
        keys.sort();
        assert!(keys.iter().map(|k| k.index()).eq(0..24));
    }
}
