# Rust

The crates aren't on crates.io. Add them from Git:

```toml
[dependencies]
torso-format = { git = "https://github.com/torso-dev/intl" }
torso-intl = { git = "https://github.com/torso-dev/intl" }
```

`torso-format` has the formatters, and `torso-intl` the messages and catalogues:

```rust
use torso_intl::{BidiIsolation, Bundle, Catalogue, Value};

let mut bundle = Bundle::new(&["fr-CA".into()])?; // looks in fr-CA, then fr
bundle.add(Catalogue::from_json(r#"{"v":1,"locale":"fr","messages":{
    "items": ".input {$n :integer}\n.match $n\none {{{$n} article}}\n* {{{$n} articles}}"}}"#)?)?;
let out = bundle.format("items", &[("n".into(), Value::Number(3.0))]);
assert_eq!(out.to_string_with(BidiIsolation::None), "3 articles");
```

- **`Message`**: one parsed and validated MF2 message, with `format` (to parts) and
  `format_to_string`.
- **`Catalogue`**: a locale's messages from JSON, parsed lazily. `compile`, `check` and `to_json`
  are for tooling.
- **`Bundle`**: catalogues for a fallback chain of locales. `format` returns the parts, the errors
  and the locale the message came from.
- **`mf1::convert`**: MF1 to MF2.
- **`pseudo`**: pseudo-localisation.
- **Locale helpers**: `negotiate`, `fallback_chain` and `direction`.

Formatting never fails: problems are `MessageError`s next to the output. Parsing and catalogue
loading return `IntlError` ([Errors](errors.md)).

Features:

- `embedded-data` (default): builds the 19 MB data file in. Without it, load one with
  `torso_format::load_pack`.
- `nfc` (default): Unicode normalisation of names and keys, as the spec requires.
- `tooling` (default): MF1 conversion, pseudo-localisation and compiling catalogues.

For the full API, run `cargo doc -p torso-intl -p torso-format --open` in a checkout.
