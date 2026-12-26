# torso-format-datagen

Builds the data file from pinned releases of CLDR, ICU4X and the time zone database:

```sh
cargo run --release -p torso-format-datagen -- crates/torso-format/data/torso-format.postcard
```

It downloads the sources the first time, and gives the same bytes every time. To build a smaller file
for an app, see [Smaller data files](../../docs/format/data.md).

To update CLDR or the time zones, change the versions of ICU4X or `jiff-tzdb`, run it again, and review
which strings changed in the tests.
