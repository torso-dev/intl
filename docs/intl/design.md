# Design

This page is for contributors, and for anyone deciding whether to rely on Torso Format and Intl.

## One engine

Both packages run the same Rust code everywhere: WebAssembly in browsers, a native library in
Node.js, and a native library called through JSI in React Native.

| Path                          | What                                                                    |
| ----------------------------- | ----------------------------------------------------------------------- |
| `crates/torso-format`         | Formatting: ICU4X, plus what `Intl` has and ICU4X doesn't               |
| `crates/torso-format-datagen` | Builds the data file from Unicode's and IANA's releases                 |
| `crates/intl`                 | MessageFormat 2: parsing, checking, formatting, catalogues and fallback |
| `crates/torso-format-ffi`     | What the Rust exposes to JavaScript, for both packages                  |
| `packages/format`             | `Intl`-shaped classes over those bindings                               |
| `packages/format-native/*`    | The Node.js library, one package for each platform                      |
| `packages/intl`               | Loading catalogues, the React components and the command line           |
| `packages/intl-data`          | The data file                                                           |

Intl is compiled into Format's binary. Almost every message needs a number, date or plural, so a
separate one would mean two copies of ICU4X, and a call back through JavaScript for each value. The
cost is about 116 KB gzipped of WebAssembly for people who only use Format. If you build it yourself,
the `intl` feature of `torso-format-ffi` leaves it out.

The WebAssembly build doesn't have the parts only the command line needs: compiling catalogues,
converting MessageFormat 1, and pseudo-languages.

## Data

The data file is pinned to one version of CLDR and of the time zone database, and committed to the
repository, so output changes only when we change it. The tests record exact output, so an update
shows every string that moved. Text in snapshots or documents can change after an update, so read
the changelog before you take one.

## Messages

- **MessageFormat 2** follows the Unicode specification (LDML 48) and is tested against
  [its test suite](conformance.md). Functions the specification marks as drafts, `:unit`, `:date`,
  `:time` and `:datetime`, may change with it.
- **MessageFormat 1** is parsed by the code behind Format's `MessageFormat`, then converted. There's
  one formatter, so a converted message means the same.
- **Compiled catalogues hold message text**, not a parsed form. Text is smaller once compressed, has
  no format to keep compatible, and is parsed only when first used.
- **Markup is never HTML.** It comes out as parts, and only the components you name can render it.
- **Formatting doesn't throw.** A bad translation shows a placeholder or the next language's text, and
  is reported to `onError`.

## Security

Translations often come from outside, so they're treated as untrusted:

- Nothing is evaluated as code, so a strict content security policy works.
- A catalogue is limited to 8 MB. A message is limited to 64 KB, and to 1,024 declarations, selectors
  or variants.
- Message IDs such as `__proto__` are ordinary names.
- The command line rejects XLIFF with entities or a `DOCTYPE`, and writes only inside the project.

## Size

The tests hold `@torso/intl` to 4 KB gzipped, and its React components to 2 KB, not counting Format.
