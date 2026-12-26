//! The data pack mapped from a file (`load_pack_file`), as React Native's builds do with the pack
//! `@torso/intl-data` ships. One test, since the pack is loaded once per process.

use std::io::Write;

use torso_format::{DisplayNames, DisplayNamesOptions, load_pack_file, set_pack_file};

const PACK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/data/torso-format.postcard");

/// The pack inside a bigger file, at an offset that isn't page-aligned, as an asset stored
/// uncompressed in an APK is.
fn padded(prefix: usize) -> (std::path::PathBuf, u64) {
    let pack = std::fs::read(PACK).unwrap();
    let path = std::env::temp_dir().join(format!("torso-format-pack-{}.bin", std::process::id()));
    let mut f = std::fs::File::create(&path).unwrap();
    f.write_all(&vec![0xA5; prefix]).unwrap();
    f.write_all(&pack).unwrap();
    f.write_all(b"trailing bytes another asset owns").unwrap();
    (path, pack.len() as u64)
}

#[test]
fn maps_a_range_of_a_file() {
    let (path, len) = padded(4097);
    let p = path.to_str().unwrap();

    // Bad ranges fail before anything is mapped or set.
    let past = load_pack_file(p, 4097, len + 34).unwrap_err().to_string();
    assert!(past.contains("past the end"), "{past}");
    assert!(set_pack_file(p, u64::MAX, 2).is_err());
    assert!(set_pack_file(p, 0, 0).is_err());
    let missing = set_pack_file("/no/such/torso.postcard", 0, 1).unwrap_err();
    assert!(
        missing.to_string().contains("/no/such/torso.postcard"),
        "{missing}"
    );

    assert!(load_pack_file(p, 4097, len).unwrap());
    // The first pack is kept.
    assert!(!load_pack_file(p, 4097, len).unwrap());

    let names = DisplayNames::new(
        &["de".to_owned()],
        &DisplayNamesOptions {
            kind: Some("language".to_owned()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(names.of("fr").unwrap().as_deref(), Some("Französisch"));

    // A file can still be set (and is then unused); only the first setting is kept.
    assert!(set_pack_file(p, 4097, len).unwrap());
    assert!(!set_pack_file(p, 4097, len).unwrap());
    std::fs::remove_file(path).unwrap();
}
