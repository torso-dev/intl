#![no_main]

use libfuzzer_sys::fuzz_target;
use torso_intl::pseudo::{self, Style};
use torso_intl::{BidiIsolation, Message, Value, mf1};

fn check(m: &Message) {
    // What `torso-intl compile` writes has to mean what the source did.
    let source = m.to_source();
    let again = Message::parse(&source)
        .unwrap_or_else(|e| panic!("{source:?} doesn't parse back: {e}"));
    assert_eq!(again.to_source(), source);

    let args: Vec<_> = m
        .arguments()
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let value = match i % 3 {
                0 => Value::Number(1234.5),
                1 => Value::String("עברית".to_owned()),
                _ => Value::Number(1.0),
            };
            (name.clone(), value)
        })
        .collect();
    for locale in ["en", "ar"] {
        let locales = [locale.to_owned()];
        let text = |m: &Message| {
            m.format(&locales, &args)
                .to_string_with(BidiIsolation::Default)
        };
        assert_eq!(text(m), text(&again), "{source:?} formats differently");
    }
    if let Ok(p) = pseudo::message(m, Style::Accented) {
        p.format(&["en".to_owned()], &args);
    }
}

fuzz_target!(|source: &str| {
    if let Ok(m) = Message::parse(source) {
        check(&m);
    }
    if let Ok(m) = mf1::convert(source) {
        check(&m);
    }
});
