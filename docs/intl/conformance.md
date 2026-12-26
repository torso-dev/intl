# Conformance and testing

## The MessageFormat WG suite

`crates/intl/tests/mf2/` vendors the Unicode MessageFormat Working Group's test suite, at a
pinned commit under the Unicode License. It covers syntax, syntax errors, data model errors,
pattern selection, fallback, bidi, the `u:` options and every default function, and
`cargo test -p torso-intl --test conformance` runs all of it. Tests that need the suite's own
`:test:*` functions are skipped, because Torso Intl has no custom-function hook yet. Everything
else passes.

Functions the spec marks Draft (`:unit`, `:date`, `:time`, `:datetime`) follow the current draft.
Their formatted output is Torso Format's, which is pinned to CLDR 49.

## Torso Intl's own tests

- **`crates/intl/tests/intl.rs`**: plurals in English, German, Russian and Arabic, gender with
  several selectors, exact decimals, dates, bidi, markup, fallback, syntax-error positions,
  limits, catalogues, bundles and CLDR fallback, negotiation, MF1 conversion
  (formatted against MF1's own meaning), pseudo-localisation, and serialisation round trips.
- **`crates/torso-format-ffi/tests/intl.rs`**: the bindings.
- **`packages/intl/test`**: the TypeScript API and React rendering, run on both Format engines
  Node can load (wasm, as browsers run it, and native N-API, as Node and React Native run it).
  It also covers the CLI's commands on a fixture app.
