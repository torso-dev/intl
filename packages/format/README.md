# Torso Format

`Intl` formatting that gives the same result in every browser, Node.js and React Native.

The built-in `Intl` depends on the browser, the Node.js version and the phone's OS, so the same date
or price can come out differently on each. Torso Format brings its own engine and locale data
([ICU4X](https://icu4x.unicode.org), CLDR 49 and time zones 2026f), with the API you already know.

- `NumberFormat`, `DateTimeFormat`, `PluralRules`, `ListFormat`, `RelativeTimeFormat`,
  `DurationFormat`, `DisplayNames`, `Collator` and `Segmenter`, as in `Intl`.
- ICU `MessageFormat`, as in react-intl.
- Every CLDR locale, and exact decimals from strings.
- Can replace the global `Intl`, or fill in only what's missing.

For translated apps, [`@torso/intl`](https://github.com/torso-dev/intl/tree/main/packages/intl) adds
message catalogues, React components and a command line on the same engine.

## Install

```sh
npm install @torso/format @torso/intl-data
```

On React Native, also install the library that loads the native code, then run `pod install` and
rebuild the app:

```sh
npm install @torso/format @torso/intl-data @ubjs/react-native@0.31.0-8
```

You need the New Architecture, and Android 10 (API 29) or iOS 15.1 or later. The package has Android
builds for `arm64-v8a` and `x86_64`.

## Use

```ts
import { DateTimeFormat, NumberFormat, init } from "@torso/format";

await init(); // loads the engine in the browser; does nothing in Node.js and React Native

new NumberFormat("fr-FR", { style: "currency", currency: "EUR" }).format("1234.50");
// "1 234,50 €"

new DateTimeFormat("en-GB", { dateStyle: "long", timeZone: "UTC" }).format(new Date("2026-12-10"));
// "10 December 2026"
```

To use it through the global `Intl` instead, including `toLocaleString`:

```ts
import { install } from "@torso/format/intl";

install();
```

## Do you need it?

Use it when output has to match: a price in an app and on its receipt, text rendered on a server and
again in the browser, or snapshots in tests. It also helps on React Native, where `Intl` varies by
phone and some of it is missing on older ones.

Otherwise, use the browser's own `Intl`. It's faster and there's nothing to download. Torso Format
loads about 0.8 MB of WebAssembly and 7.6 MB of data (both gzipped), though a
[smaller data file](https://github.com/torso-dev/intl/blob/main/docs/format/data.md) for four languages is about 0.6 MB.

## Guides

- [Browsers, Node.js and React Native](https://github.com/torso-dev/intl/blob/main/docs/format/platforms.md)
- [API](https://github.com/torso-dev/intl/blob/main/docs/format/api.md)
- [Messages](https://github.com/torso-dev/intl/blob/main/docs/format/messages.md)
- [Smaller data files](https://github.com/torso-dev/intl/blob/main/docs/format/data.md)
- [Differences from `Intl`](https://github.com/torso-dev/intl/blob/main/docs/format/differences.md)

## Licence

[MIT](https://github.com/torso-dev/intl/blob/main/LICENSE). The locale data in `@torso/intl-data` is
Unicode's, under the [Unicode licence](https://www.unicode.org/license.txt).
