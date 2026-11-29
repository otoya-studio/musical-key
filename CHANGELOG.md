# Changelog

All notable changes to this crate are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `KeyNotation::Short` (`C`, `Am`), and `MusicalKey::spell` with a `Spelling`: sharps, flats or
  the usual choice (`Accidentals`), in ASCII or with `♯` and `♭`.
- Relations between keys: `transpose`, `parallel`, `camelot_number`, `camelot_step` (two
  steps is the DJ's "energy boost"), `compatible` and `all`.
- `no_std` (with `alloc`) without the `detect` feature.
- A `serde` feature: `MusicalKey` serializes as its standard name and reads every notation
  `parse` reads; `Mode` as `"major"` or `"minor"`.
- Detection extras, all opt-in, the default result unchanged: other key profiles
  (`Profile`, `KeyDetector::with_profile`), key changes over time
  (`KeyDetector::with_timeline`, `finish_timeline`, `KeySegment`) and the tuning in cents
  (`KeyDetector::tuning`).
- A benchmark (`cargo bench`) of key detection and parsing.

### Changed

- Parsing allocates nothing.
- Detectors share one FFT plan and window, so creating one costs little.
- `#[must_use]` on the detector's constructors and results.

## [0.1.0]

First release.
