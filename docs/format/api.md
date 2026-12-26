# API

The classes take the same arguments and options as `Intl`'s, have the same `format`, `formatToParts`
and `resolvedOptions` methods, and throw the same `RangeError`s and `TypeError`s. This page lists what
else they do. Your editor shows the documentation for each.

| Class                | Also                                                                                       |
| -------------------- | ------------------------------------------------------------------------------------------ |
| `NumberFormat`       | Formats decimal strings exactly, never as floats. `formatMany(values)`                     |
| `DateTimeFormat`     | `formatMany(dates)`. The `devicePreferences` option follows the user's 12 or 24-hour clock |
| `PluralRules`        | `selectMany(values)`. The `notation` and `compactDisplay` options, from ES2025             |
| `ListFormat`         |                                                                                            |
| `RelativeTimeFormat` |                                                                                            |
| `DurationFormat`     | Takes objects or a `Temporal.Duration`, not duration strings such as `"PT1H"`              |
| `DisplayNames`       |                                                                                            |
| `Collator`           |                                                                                            |
| `Segmenter`          |                                                                                            |
| `MessageFormat`      | Not in `Intl`. See [Messages](messages.md)                                                 |

| Function                                                         | What it does                                                    |
| ---------------------------------------------------------------- | --------------------------------------------------------------- |
| `init(options?)`                                                 | Loads the engine. See [Browsers](platforms.md#browsers)         |
| `isReady()`, `backend()`                                         | Whether it has loaded, and whether it's `"native"` or `"wasm"`  |
| `formatMany(formatter, values)`                                  | The same as `formatter.formatMany(values)`                      |
| `getCanonicalLocales`, `supportedLocalesOf`, `supportedValuesOf` | As in `Intl`                                                    |
| `supportedUnits()`                                               | The units `NumberFormat` accepts                                |
| `setDefaultLocale`, `setDefaultTimeZone`, `setDevicePreferences` | Change the defaults, which come from the device                 |
| `defaultLocale`, `defaultTimeZone`, `devicePreferences`          | Read them                                                       |
| `dataVersion()`                                                  | The CLDR, time zone and engine versions, for logs and snapshots |
| `clearCache()`                                                   | Frees the data kept for formatters made so far                  |

## Fixed or personal output

An invoice should look the same for everyone, so by default nothing about the device changes the
output except the default locale and time zone. In your app's own screens, follow the user's clock:

```ts
new DateTimeFormat("en-GB", { dateStyle: "medium", timeZone: "UTC" }); // the same everywhere
new DateTimeFormat(locale, { timeStyle: "short", devicePreferences: true }); // the user's clock
```
