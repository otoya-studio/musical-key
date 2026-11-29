//! Musical keys: a type for the 24 major and minor keys, their notations, and key detection
//! from audio.
//!
//! - [`MusicalKey`] names a key, numbers it 0–23 for storage, writes it in standard, Camelot
//!   or Open Key notation ([`KeyNotation`]), reads all three back (as found in the key tags of
//!   music files), and tells which keys mix well in a DJ set.
//! - [`KeyDetector`] (feature `detect`, on by default) reads the key of a recording from its
//!   samples with the Krumhansl–Kessler profile method; see the [`detect`] module for how.
//!
//! ```
//! use musical_key::{KeyNotation, MusicalKey};
//!
//! let key: MusicalKey = "8A".parse()?;
//! assert_eq!(key.label(KeyNotation::Standard), "A minor");
//! assert_eq!(key.relative().to_string(), "C major");
//! # Ok::<(), musical_key::ParseKeyError>(())
//! ```

// The library itself never panics on bad input; tests may unwrap.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
// Keys and notations need only `core` and `alloc`; detection uses the FFT and `std`.
#![cfg_attr(not(any(test, feature = "detect")), no_std)]

extern crate alloc;

#[cfg(feature = "detect")]
pub mod detect;
mod key;

#[cfg(feature = "detect")]
pub use detect::{Harmony, KeyDetector, KeyEstimate, KeySegment, Profile};
pub use key::{Accidentals, KeyNotation, Mode, MusicalKey, ParseKeyError, Spelling};

// The README's examples run as doctests, so they stay correct. One of them detects a key.
#[cfg(all(doctest, feature = "detect"))]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
