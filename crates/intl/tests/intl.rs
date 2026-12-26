//! torso-intl beyond the WG suite: catalogues, bundles, MF1 conversion, pseudo-localisation,
//! negotiation, limits and serialisation.
#![cfg(feature = "tooling")]

use torso_intl::pseudo::{self, Style};
use torso_intl::{
    BidiIsolation, Bundle, Catalogue, Dir, ErrorKind, IntlError, MAX_MESSAGE_LEN, Message, Value,
    mf1, negotiate,
};

fn s(v: &str) -> Value {
    Value::String(v.to_owned())
}

fn n(v: f64) -> Value {
    Value::Number(v)
}

fn args(a: &[(&str, Value)]) -> Vec<(String, Value)> {
    a.iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect()
}

fn fmt(locale: &str, src: &str, a: &[(&str, Value)]) -> String {
    let m = Message::parse(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    let f = m.format(&[locale.to_owned()], &args(a));
    assert!(f.errors.is_empty(), "{src}: {:?}", f.errors);
    f.to_string_with(BidiIsolation::None)
}

const ITEMS: &str =
    ".input {$n :integer}\n.match $n\n0 {{No items}}\none {{{$n} item}}\n* {{{$n} items}}";

#[test]
fn plurals_select_by_locale() {
    assert_eq!(fmt("en", ITEMS, &[("n", n(0.0))]), "No items");
    assert_eq!(fmt("en", ITEMS, &[("n", n(1.0))]), "1 item");
    assert_eq!(fmt("en", ITEMS, &[("n", n(1500.0))]), "1,500 items");
    assert_eq!(fmt("de", ITEMS, &[("n", n(1500.0))]), "1.500 items");
    let ru = ".input {$n :integer}\n.match $n\none {{{$n} файл}}\nfew {{{$n} файла}}\nmany {{{$n} файлов}}\n* {{{$n} файла}}";
    assert_eq!(fmt("ru", ru, &[("n", n(21.0))]), "21 файл");
    assert_eq!(fmt("ru", ru, &[("n", n(23.0))]), "23 файла");
    assert_eq!(fmt("ru", ru, &[("n", n(25.0))]), "25 файлов");
    // Arabic has six categories; `two` and `zero` are real there.
    let ar = ".input {$n :integer}\n.match $n\nzero {{z}}\none {{o}}\ntwo {{t}}\nfew {{f}}\nmany {{m}}\n* {{x}}";
    assert_eq!(fmt("ar", ar, &[("n", n(2.0))]), "t");
    assert_eq!(fmt("ar", ar, &[("n", n(11.0))]), "m");
}

#[test]
fn gender_and_nested_selection() {
    let src = ".input {$g :string}\n.input {$n :integer}\n.match $g $n\nfemale one {{She has one cat}}\nfemale * {{She has {$n} cats}}\nmale one {{He has one cat}}\n* one {{They have one cat}}\n* * {{They have {$n} cats}}";
    assert_eq!(
        fmt("en", src, &[("g", s("female")), ("n", n(3.0))]),
        "She has 3 cats"
    );
    assert_eq!(
        fmt("en", src, &[("g", s("male")), ("n", n(1.0))]),
        "He has one cat"
    );
    assert_eq!(
        fmt("en", src, &[("g", s("male")), ("n", n(2.0))]),
        "They have 2 cats"
    );
    assert_eq!(
        fmt("en", src, &[("g", s("x")), ("n", n(1.0))]),
        "They have one cat"
    );
}

#[test]
fn values_keep_exact_decimals_and_dates() {
    assert_eq!(
        fmt(
            "en",
            "{$v :number}",
            &[("v", Value::Decimal("12345678901234567890.25".into()))]
        ),
        "12,345,678,901,234,567,890.25"
    );
    assert_eq!(
        fmt(
            "en",
            "{$d :date length=long timeZone=UTC}",
            &[("d", Value::Date(0.0))]
        ),
        "January 1, 1970"
    );
    assert_eq!(
        fmt("fr", "{|2024-03-05| :date length=long}", &[]),
        "5 mars 2024"
    );
}

#[test]
fn bidi_isolation_follows_the_default_strategy() {
    let m = Message::parse("{$name} replied").unwrap();
    let f = m.format(&["en".into()], &args(&[("name", s("علي"))]));
    assert_eq!(
        f.to_string_with(BidiIsolation::Default),
        "\u{2068}علي\u{2069} replied"
    );
    assert_eq!(f.to_string_with(BidiIsolation::None), "علي replied");
    assert_eq!(f.dir, Dir::Ltr);
    // In an RTL message, numbers in the locale's own direction aren't isolated as LTR spans.
    let m = Message::parse("لديك {$n :integer} رسائل").unwrap();
    let f = m.format(&["he".into()], &args(&[("n", n(3.0))]));
    assert_eq!(f.dir, Dir::Rtl);
    assert_eq!(f.parts[1].dir, Some(Dir::Rtl));
}

#[test]
fn markup_is_parts_never_html() {
    let m = Message::parse("Read the {#link href=|/terms|}terms{/link}{#br/}").unwrap();
    let f = m.format(&["en".into()], &[]);
    let kinds: Vec<_> = f.parts.iter().map(|p| p.kind).collect();
    assert_eq!(kinds, ["text", "markup", "text", "markup", "markup"]);
    assert_eq!(
        f.parts[1].options,
        vec![("href".to_owned(), "/terms".to_owned())]
    );
    assert_eq!(f.to_string_with(BidiIsolation::None), "Read the terms");
    // Text that looks like HTML stays text.
    assert_eq!(
        fmt("en", "<b>{$x}</b>", &[("x", s("<script>"))]),
        "<b><script></b>"
    );
}

#[test]
fn errors_fall_back_without_failing() {
    let m = Message::parse("Hi {$name}, you have {$n :number}").unwrap();
    let f = m.format(&["en".into()], &args(&[("n", s("lots"))]));
    assert_eq!(
        f.to_string_with(BidiIsolation::None),
        "Hi {$name}, you have {$n}"
    );
    let codes: Vec<_> = f.errors.iter().map(|e| e.kind).collect();
    assert_eq!(
        codes,
        [ErrorKind::UnresolvedVariable, ErrorKind::BadOperand]
    );
}

#[test]
fn syntax_errors_say_where() {
    let Err(IntlError::Syntax { line, column, .. }) =
        Message::parse(".input {$n :number}\n.match $n\none {{x}}\n* {{y}")
    else {
        panic!("expected a syntax error");
    };
    assert_eq!((line, column), (4, 6));
    let e = Message::parse(".input {$n :number} .match $n one {{x}}").unwrap_err();
    assert_eq!(e.code(), "missing-fallback-variant");
}

#[test]
fn limits_bound_hostile_input() {
    let long = "a".repeat(MAX_MESSAGE_LEN + 1);
    assert!(Message::parse(&long).is_err());
    // Deep nesting can't exist in MF2, but long flat input must still be fast and safe.
    let many = "{$x}".repeat(10_000);
    let f = Message::parse(&many)
        .unwrap()
        .format(&["en".into()], &args(&[("x", s("y"))]));
    assert_eq!(f.parts.len(), 10_000);
    assert!(Catalogue::from_json(r#"{"v":2,"locale":"en","messages":{}}"#).is_err());
    assert!(Catalogue::from_json(r#"{"v":1,"locale":"en","messages":{"":"x"}}"#).is_err());
    assert!(Catalogue::from_json(r#"{"v":1,"locale":"not a locale!","messages":{}}"#).is_err());
}

#[test]
fn prototype_like_ids_are_plain_ids() {
    let cat = Catalogue::from_json(
        r#"{"v":1,"locale":"en","messages":{"__proto__":"P","constructor":"C"}}"#,
    )
    .unwrap();
    let mut b = Bundle::new(&["en".into()]).unwrap();
    b.add(cat).unwrap();
    assert_eq!(
        b.format("__proto__", &[])
            .to_string_with(BidiIsolation::None),
        "P"
    );
    assert_eq!(
        b.format("toString", &[])
            .to_string_with(BidiIsolation::None),
        "{toString}"
    );
}

#[test]
fn bundles_fall_back_through_cldr_parents() {
    let mut b = Bundle::new(&["en-AU".into()]).unwrap();
    assert_eq!(b.locales(), ["en-AU", "en-001", "en"]);
    b.add(
        Catalogue::from_json(r#"{"v":1,"locale":"en","messages":{"colour":"color","hi":"Hi"}}"#)
            .unwrap(),
    )
    .unwrap();
    b.add(
        Catalogue::from_json(
            r#"{"v":1,"locale":"en-001","messages":{"colour":"colour","broken":"{oops"}}"#,
        )
        .unwrap(),
    )
    .unwrap();
    let f = b.format("colour", &[]);
    assert_eq!(f.to_string_with(BidiIsolation::None), "colour");
    assert_eq!(f.locale.as_deref(), Some("en-001"));
    assert_eq!(b.format("hi", &[]).locale.as_deref(), Some("en"));
    // A broken translation is skipped for the next locale's, and reported.
    let broken = b.format("broken", &[]);
    assert_eq!(broken.formatted.errors[0].kind, ErrorKind::BadMessage);
    assert!(
        b.add(Catalogue::from_json(r#"{"v":1,"locale":"de","messages":{}}"#).unwrap())
            .is_err()
    );
}

#[test]
fn traditional_chinese_never_falls_back_to_simplified() {
    let b = Bundle::new(&["zh-TW".into()]).unwrap();
    assert!(!b.locales().contains(&"zh".to_owned()) || b.locales().contains(&"zh-Hant".to_owned()));
    assert_eq!(
        negotiate(&["zh-TW".into()], &["zh-CN".into(), "zh-Hant".into()]),
        Some("zh-Hant".into())
    );
    assert_eq!(negotiate(&["zh-TW".into()], &["zh-CN".into()]), None);
}

#[test]
fn negotiation_prefers_the_users_order() {
    let available: Vec<String> = ["en", "fr", "fr-CA", "pt-PT", "es-419"]
        .map(String::from)
        .to_vec();
    let pick = |r: &[&str]| {
        negotiate(
            &r.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>(),
            &available,
        )
    };
    assert_eq!(pick(&["fr-CA"]), Some("fr-CA".into()));
    assert_eq!(pick(&["fr-BE", "en"]), Some("fr".into()));
    assert_eq!(pick(&["de", "en-GB"]), Some("en".into()));
    assert_eq!(pick(&["pt-AO"]), Some("pt-PT".into()));
    assert_eq!(pick(&["es-MX"]), Some("es-419".into()));
    assert_eq!(pick(&["not a tag", "fr"]), Some("fr".into()));
    assert_eq!(pick(&["ja"]), None);
}

#[test]
fn compiled_catalogues_keep_only_used_keys() {
    let cat = Catalogue::from_json(
        r#"{"v":1,"locale":"en","ns":"cart","messages":{
            "a": "A {$x}", "b": {"message": "{n, plural, one {# item} other {# items}}", "syntax": "mf1", "description": "Basket"}, "c": "C"}}"#,
    )
    .unwrap();
    let out = cat.compile(Some(&["a".into(), "b".into()])).unwrap();
    let compiled = Catalogue::from_json(&out).unwrap();
    assert_eq!(compiled.ids(), ["a", "b"]);
    assert_eq!(compiled.namespace(), Some("cart"));
    let b = compiled.entry("b").unwrap();
    assert!(
        !b.mf1 && b.source.starts_with(".local $n_plural = {$n :number}"),
        "{}",
        b.source
    );
    let bad = Catalogue::from_json(r#"{"v":1,"locale":"en","messages":{"x":"{oops"}}"#).unwrap();
    let e = bad.compile(None).unwrap_err();
    assert!(e.to_string().starts_with("x: "), "{e}");
    assert_eq!(bad.check().len(), 1);
}

fn mf1_eq(src: &str, a: &[(&str, Value)], expected: &str) {
    let m = mf1::convert(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    let out = m.format(&["en".into()], &args(a));
    assert!(
        out.errors.is_empty(),
        "{src}: {:?}\n{}",
        out.errors,
        m.to_source()
    );
    assert_eq!(
        out.to_string_with(BidiIsolation::None),
        expected,
        "{}",
        m.to_source()
    );
    // The converted source parses back to the same message.
    assert_eq!(Message::parse(&m.to_source()).unwrap(), m);
}

#[test]
fn mf1_converts_with_its_meaning() {
    let plural = "You have {n, plural, =0 {no messages} one {# message} other {# messages}}.";
    mf1_eq(plural, &[("n", n(0.0))], "You have no messages.");
    mf1_eq(plural, &[("n", n(1.0))], "You have 1 message.");
    mf1_eq(plural, &[("n", n(1000.0))], "You have 1,000 messages.");
    let offset = "{n, plural, offset:1 =0 {Nobody} =1 {{host}} one {{host} and # other} other {{host} and # others}}";
    mf1_eq(offset, &[("n", n(1.0)), ("host", s("Ana"))], "Ana");
    mf1_eq(
        offset,
        &[("n", n(2.0)), ("host", s("Ana"))],
        "Ana and 1 other",
    );
    mf1_eq(
        offset,
        &[("n", n(5.0)), ("host", s("Ana"))],
        "Ana and 4 others",
    );
    mf1_eq(
        "{p, selectordinal, one {#st} two {#nd} few {#rd} other {#th}}",
        &[("p", n(22.0))],
        "22nd",
    );
    mf1_eq(
        "{g, select, female {{n, plural, one {her # cat} other {her # cats}}} other {{n, plural, one {their # cat} other {their # cats}}}}",
        &[("g", s("female")), ("n", n(2.0))],
        "her 2 cats",
    );
    mf1_eq(
        "{d, date, long}",
        &[("d", Value::Date(1_709_600_000_000.0))],
        "March 5, 2024",
    );
    mf1_eq("{v, number, percent}", &[("v", n(0.25))], "25%");
    mf1_eq("{v, number, ::currency/EUR}", &[("v", n(3.5))], "€3.50");
    mf1_eq("Click <a>here</a>", &[], "Click here");
    mf1_eq("It''s '{literal}'", &[], "It's {literal}");
    assert!(
        mf1::convert("{0}").is_err(),
        "positional arguments aren't MF2 names"
    );
    assert!(
        mf1::convert("{n, plural, one {x}}").is_err(),
        "MF1 requires `other`"
    );
}

#[test]
fn pseudo_localisation_keeps_placeholders() {
    let cat = Catalogue::from_json(&format!(
        r#"{{"v":1,"locale":"en","messages":{{"items":{},"link":"Read {{#a}}more{{/a}}"}}}}"#,
        serde_json::to_string(ITEMS).unwrap()
    ))
    .unwrap();
    let (accented, failed) = pseudo::catalogue(&cat, Style::Accented).unwrap();
    assert_eq!(failed, Vec::<String>::new());
    assert_eq!(accented.locale(), "en-XA");
    let mut b = Bundle::new(&["en-XA".into()]).unwrap();
    b.add(accented).unwrap();
    assert_eq!(
        b.format("items", &args(&[("n", n(3.0))]))
            .to_string_with(BidiIsolation::None),
        "[3 îîţéém̃š]".replace("m̃", "ɱ")
    );
    assert_eq!(
        b.format("link", &[]).to_string_with(BidiIsolation::None),
        "[Ŕééåå𝑑 ɱööŕéé]".replace('𝑑', "đ")
    );

    let (rtl, _) = pseudo::catalogue(&cat, Style::Rtl).unwrap();
    assert_eq!(rtl.locale(), "ar-XB");
    let mut b = Bundle::new(&["ar-XB".into()]).unwrap();
    assert_eq!(b.dir(), Dir::Rtl);
    b.add(rtl).unwrap();
    let f = b.format("items", &args(&[("n", n(2.0))]));
    assert_eq!(
        f.to_string_with(BidiIsolation::None),
        "2\u{202E} items\u{202C}"
    );
}

#[test]
fn serialisation_round_trips() {
    for src in [
        "Hello {$name}!",
        "  leading space and {|quoted literal| :string}",
        "{{.starts with a dot}}",
        "escapes \\{ \\} \\\\ and {|a\\|b|}",
        ITEMS,
        ".local $x = {$y :number minimumFractionDigits=2 @translate=no}\n{{{$x} {#b id=$z}x{/b} {#img src=|a b| /}}}",
    ] {
        let m = Message::parse(src).unwrap();
        let back = Message::parse(&m.to_source())
            .unwrap_or_else(|e| panic!("{src} → {}: {e}", m.to_source()));
        assert_eq!(back, m, "{src}");
    }
}

#[test]
fn mf1_argument_names_are_normalised() {
    // `é` as `e` and a combining accent, found by either spelling.
    let src = "{re\u{301}sume\u{301}} {r\u{e9}sum\u{e9}, plural, one {# page} other {# pages}} \
               {re\u{301}sume\u{301}, plural, one {left} other {left}}";
    for name in ["re\u{301}sume\u{301}", "r\u{e9}sum\u{e9}"] {
        mf1_eq(src, &[(name, n(2.0))], "2 2 pages left");
    }
    // Both spellings of the argument share one selector.
    let m = mf1::convert(src).unwrap();
    assert_eq!(m.to_source().matches(".local").count(), 1);
    // A name that starts with a combining mark, found by fuzzing.
    mf1_eq("{\u{343}x}", &[("\u{313}x", s("y"))], "y");
}

#[test]
fn names_that_normalise_to_punctuation_are_refused() {
    // U+037E normalises to `;`, and U+1FEF to a backtick.
    for c in ['\u{37e}', '\u{1fef}'] {
        assert!(Message::parse(&format!("{{$a{c}}}")).is_err());
        assert!(mf1::convert(&format!("{{a{c}}}")).is_err());
    }
}

#[test]
fn mf1_that_has_no_readable_mf2_is_refused() {
    assert!(mf1::convert("a\0b").is_err());
    // 2 × 2 variants, each with a copy of 20 KB of text.
    let long = format!(
        "{} {{a, plural, one {{x}} other {{y}}}} {{b, plural, one {{x}} other {{y}}}}",
        "z".repeat(20_000)
    );
    assert!(mf1::convert(&long).is_err());
}
