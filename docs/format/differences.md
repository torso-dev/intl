# Differences from Intl

Torso Format follows ECMA-402, the `Intl` specification, with CLDR 49 locale data. Browsers and Node.js
use a different engine (ICU) and often older data, so some output differs. These are the differences
we know of, compared with Node.js 26 (ICU 78, CLDR 48).

## Dates and times

| What                            | Torso Format                                 | Node.js                    |
| ------------------------------- | -------------------------------------------- | -------------------------- |
| Time in `en-IN`                 | `3:45 PM`                                    | `3:45 pm`                  |
| Hour alone in `fr`              | `15`                                         | `15 h`                     |
| `{ year, month, day }` in `de`  | `10.01.2026`                                 | `10.1.2026`                |
| Short month and weekday in `ja` | `2026/01/10(土)`                             | `2026年1月10日(土)`        |
| Date range in `ru`              | `10—13 янв. 2026 г.`                         | `10–13 янв. 2026 г.`       |
| Medium date, `iso8601` calendar | `2026 Jan 10`                                | `2026  10`                 |
| Years before 1 CE               | `4/20/271822 BC`                             | `4/20/271822`              |
| `timeZone: "Asia/Calcutta"`     | Resolves to `Asia/Kolkata`, the current name | Stays `Asia/Calcutta`      |
| `supportedValuesOf("timeZone")` | Current names only, including `UTC`          | Older names, without `UTC` |
| `calendar: "islamic"`           | Resolves to `islamic-tbla`                   | Stays `islamic`            |

- In English, the space before AM or PM is a narrow no-break space (U+202F), as CLDR specifies. Chrome
  uses an ordinary space.
- Date ranges in calendars other than the Gregorian one always show both dates in full.
- After the year 9999, a named time zone keeps its name. Node.js shows an offset, such as `GMT-04:00`.

## Numbers

| What                                         | Torso Format          | Node.js               |
| -------------------------------------------- | --------------------- | --------------------- |
| `roundingIncrement: 5` with no other options | Rounds 12.3 to `10`   | Throws a `RangeError` |
| Percent in `bn`                              | `১২,৩৪,৫০০%`          | `১,২৩৪,৫০০%`          |
| `percent-per-hour`, short                    | `5%/h`                | `5%`                  |
| 1,234 km in `ru`, long and compact           | `1,2 тыс. километров` | `1,2 тыс. километра`  |
| Arabic digits in English (`en-u-nu-arab`)    | `١,٢٣٤.٥`             | `١٬٢٣٤٫٥`             |

## Everything else

| What                                         | Torso Format       | Node.js      |
| -------------------------------------------- | ------------------ | ------------ |
| `PluralRules` `selectRange(1, 1)` in English | `one`              | `other`      |
| `DisplayNames` region `us`, in lower case    | `United States`    | `us`         |
| `DisplayNames` language `und`                | `Unknown language` | `root`       |
| `Segmenter` words in `東京タワー`            | `東京`, `タワー`   | `東京タワー` |

- `DurationFormat` doesn't accept duration strings such as `"PT1H"`. Pass an object or a
  `Temporal.Duration`.
- `Collator` treats half of a surrogate pair on its own as U+FFFD.
