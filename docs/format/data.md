# Smaller data files

`@torso/intl-data` has every locale and formatter: 19.4 MB, or 7.6 MB gzipped. For the web, you can
build a file with only what your app uses. This needs Rust and a copy of
[the repository](https://github.com/torso-dev/intl):

```sh
cargo run --release -p torso-format-datagen -- pack.postcard --locales en,fr,de,es
```

Four locales with every formatter come to 1.7 MB, or 0.6 MB gzipped. Serve the file yourself and give
`init()` its URL:

```ts
await init({ pack: "/pack.postcard" });
```

Node.js and React Native always use the full data.

## Leaving out formatters

Add `--components` with the ones you need. What they depend on is included for you.

| Component      | Serves                                          | Alone (raw / gzip) |
| -------------- | ----------------------------------------------- | ------------------ |
| `numbers`      | `NumberFormat`                                  | 3.8 MB / 1.30 MB   |
| `dates`        | `DateTimeFormat`                                | 5.6 MB / 1.52 MB   |
| `plurals`      | `PluralRules`                                   | 0.10 MB / 0.04 MB  |
| `lists`        | `ListFormat`                                    | 0.11 MB / 0.04 MB  |
| `relative`     | `RelativeTimeFormat` (with `numbers`)           | 4.1 MB / 1.39 MB   |
| `durations`    | `DurationFormat` (with `numbers`, `lists`)      | 3.8 MB / 1.31 MB   |
| `messages`     | `MessageFormat` (with `numbers`, `dates`)       | 9.3 MB / 2.84 MB   |
| `displaynames` | `DisplayNames` (incl. 1.3 MB of currency names) | 5.5 MB / 2.13 MB   |
| `collation`    | `Collator`, `localeCompare`                     | 1.3 MB / 0.42 MB   |
| `segmentation` | `Segmenter` (2.9 MB of word dictionaries)       | 3.2 MB / 2.24 MB   |

Using a formatter whose data you left out throws an `Error` that names the component.

`Segmenter` needs word dictionaries for Japanese, Chinese, Thai, Lao, Khmer and Burmese. They're
included only if `--locales` has the language. Without them, text in those scripts is split into single
characters.
