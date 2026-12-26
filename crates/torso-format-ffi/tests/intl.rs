//! Torso Intl through Format's bindings, end to end.
#![cfg(feature = "intl")]

use torso_format_ffi::intl::{IntlBundle, IntlMessage, intl_compile_catalogue, intl_convert_mf1};
use torso_format_ffi::{FormatError, MessageArgument, set_pack_file};

fn n(name: &str, v: f64) -> MessageArgument {
    MessageArgument {
        name: name.into(),
        kind: "number".into(),
        value: v.to_string(),
    }
}

#[test]
fn intl_formats() {
    // As React Native does: the shared pack file, mapped on first use (unused when the
    // workspace's all-features run compiles it in).
    let pack = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../torso-format/data/torso-format.postcard"
    );
    let len = std::fs::metadata(pack).unwrap().len();
    assert!(set_pack_file(pack.into(), 0, len).unwrap());
    let m = IntlMessage::new(
        ".input {$n :integer}\n.match $n\none {{{$n} item}}\n* {{{$n} items}}".into(),
        "mf2".into(),
    )
    .unwrap();
    let f = m
        .format(vec!["en".into()], vec![n("n", 1234.0)], true)
        .unwrap();
    assert_eq!(f.text, "1,234 items");
    assert!(f.errors.is_empty());
    assert_eq!(m.arguments(), vec!["n".to_owned()]);

    // Syntax errors carry a code and a position.
    let Err(FormatError::Intl { code, message }) = IntlMessage::new("{oops".into(), "mf2".into())
    else {
        panic!("expected a syntax error");
    };
    assert_eq!(code, "syntax-error");
    assert!(message.contains("line 1"), "{message}");

    // Bundles fall back through CLDR parents and say where the message came from.
    let b = IntlBundle::new(vec!["fr-CA".into()]).unwrap();
    assert_eq!(b.locales(), vec!["fr-CA".to_owned(), "fr".to_owned()]);
    b.add(r#"{"v":1,"locale":"fr","messages":{"hi":"Bonjour {$name}"}}"#.into())
        .unwrap();
    let f = b
        .format(
            "hi".into(),
            vec![MessageArgument {
                name: "name".into(),
                kind: "string".into(),
                value: "Zoé".into(),
            }],
            true,
        )
        .unwrap();
    assert_eq!(f.text, "Bonjour \u{2068}Zoé\u{2069}");
    assert_eq!(f.locale.as_deref(), Some("fr"));
    let missing = b.format("nope".into(), vec![], true).unwrap();
    assert_eq!(missing.text, "{nope}");
    assert_eq!(missing.errors[0].code, "missing-message");

    assert_eq!(
        m.format(vec!["en".into()], vec![n("n", 1.0)], false)
            .unwrap()
            .text,
        "1 item"
    );
    assert!(intl_convert_mf1("{n, plural, one {# item} other {# items}}".into()).is_ok());
    assert!(
        intl_compile_catalogue(r#"{"v":1,"locale":"en","messages":{"a":"A"}}"#.into(), None)
            .is_ok()
    );
}
