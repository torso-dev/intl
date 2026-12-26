//! Without `embedded-data`, the first formatter maps the file `set_pack_file` named. Runs with
//! `cargo test -p torso-format --no-default-features --test pack_file_lazy`; the workspace's
//! all-features run compiles the pack in, so there it's empty.
#![cfg(not(feature = "embedded-data"))]

use torso_format::{
    DisplayNames, DisplayNamesOptions, FormatError, is_loaded, load_pack, set_pack_file,
};

const PACK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/data/torso-format.postcard");

fn german() -> Result<DisplayNames, FormatError> {
    DisplayNames::new(
        &["de".to_owned()],
        &DisplayNamesOptions {
            kind: Some("language".to_owned()),
            ..Default::default()
        },
    )
}

#[test]
fn maps_the_file_on_first_use() {
    assert_eq!(german().unwrap_err(), FormatError::NotLoaded);
    let len = std::fs::metadata(PACK).unwrap().len();
    assert!(set_pack_file(PACK, 0, len).unwrap());
    assert!(german().is_ok_and(|n| n.of("fr").unwrap().as_deref() == Some("Französisch")));
    assert!(is_loaded());
    // Mapped: a pack loaded afterwards changes nothing.
    assert!(!load_pack(std::fs::read(PACK).unwrap()).unwrap());
}
