//! Keys and modes through serde: a readable name out, any usual spelling in.

use musical_key::{Mode, MusicalKey};

#[test]
fn keys_serialize_by_name_and_read_any_spelling() {
    let key: MusicalKey = "8A".parse().unwrap();
    assert_eq!(serde_json::to_string(&key).unwrap(), r#""A minor""#);
    for text in [r#""A minor""#, r#""Am""#, r#""8A""#, r#""1m""#] {
        assert_eq!(
            serde_json::from_str::<MusicalKey>(text).unwrap(),
            key,
            "{text}"
        );
    }
    for key in MusicalKey::all() {
        let json = serde_json::to_string(&key).unwrap();
        assert_eq!(serde_json::from_str::<MusicalKey>(&json).unwrap(), key);
    }
    let error = serde_json::from_str::<MusicalKey>(r#""H dorian""#).unwrap_err();
    assert!(error.to_string().contains("H dorian"), "{error}");
    assert!(serde_json::from_str::<MusicalKey>("8").is_err());
}

#[test]
fn modes_serialize_as_lower_case_words() {
    assert_eq!(serde_json::to_string(&Mode::Major).unwrap(), r#""major""#);
    assert_eq!(
        serde_json::from_str::<Mode>(r#""minor""#).unwrap(),
        Mode::Minor
    );
    assert!(serde_json::from_str::<Mode>(r#""Minor""#).is_err());
}
