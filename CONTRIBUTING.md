# Contributing

Issues and pull requests are welcome.

Each release arrives here as a single commit, so a pull request is reviewed as usual but not merged
directly: once it's accepted, we add it to the next release and close the pull request with a
comment. "Closed" doesn't mean rejected.

## Layout

See the table in [the design](docs/intl/design.md#one-engine).

## Checking a change

You need Rust, Node.js 24 or later, pnpm, and `wasm-bindgen` 0.2.130
(`cargo install wasm-bindgen-cli@0.2.130 --locked`).

```sh
cargo test             # the Rust
cargo fmt && cargo clippy --all-targets
pnpm install
pnpm build             # the WebAssembly, the Node.js library and the npm packages
pnpm test              # the Rust again, and the JavaScript on both engines
pnpm check             # formatting, lint and types
```

After changing `crates/torso-format-ffi`, regenerate the bindings with
`pnpm --filter @torso/format ubrn:all`, and commit them.

If output differs from what you expect, compare it with
[the known differences](docs/format/differences.md) first. When it's a mistake, a pull request with a
failing test is the best report, along with what CLDR or ECMA-402 says it should be.

The locale data can only be fixed at its source, [CLDR](https://cldr.unicode.org).

By contributing, you agree to license your work under the [MIT licence](LICENSE).
