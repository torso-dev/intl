# Fuzzing

`message` reads any text as MessageFormat 2, and as MessageFormat 1 converted to 2. Each message it
can read has to print back to text with the same meaning, and format without a panic. It also makes the
pseudo-language version.

It needs nightly Rust and [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz):

```sh
rustup toolchain install nightly
cargo +nightly install cargo-fuzz --locked
cd crates/intl/fuzz
mkdir -p corpus/message
cargo fuzz run -O -a message corpus/message seeds/message -- -max_len=500
```

A finding is saved in `artifacts/message`. Run it again with
`cargo fuzz run -O -a message artifacts/message/<file>`.
