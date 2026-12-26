# Messages

`MessageFormat` formats ICU MessageFormat 1 messages, the syntax `intl-messageformat` and react-intl
use. For translated apps, see [Torso Intl](../intl/overview.md), which also has the newer
MessageFormat 2.

```ts
import { MessageFormat } from "@torso/format";

const inbox = new MessageFormat(
  "{name} has {count, plural, =0 {no messages} one {# message} other {# messages}} since {d, date, medium}",
  "en",
);
inbox.format({ name: "Ann", count: 1200, d: new Date("2026-12-10T12:00Z") });
// "Ann has 1,200 messages since Dec 10, 2026"
```

## Syntax

| Argument                 | Styles                                                                                                    |
| ------------------------ | --------------------------------------------------------------------------------------------------------- |
| `{name}`                 | None: the value as text                                                                                   |
| `{n, number}`            | `integer`, `percent`, or a skeleton such as `::currency/EUR .00`, `::compact-short` or `::unit/kilometer` |
| `{d, date}`, `{d, time}` | `short`, `medium`, `long`, `full`, or a skeleton such as `::yMMMd`                                        |
| `{n, plural, …}`         | `one`, `few` and so on, exact cases such as `=0`, `offset:`, and `#` for the number                       |
| `{n, selectordinal, …}`  | The same, for 1st, 2nd and 3rd                                                                            |
| `{g, select, …}`         | Any names                                                                                                 |

Every `plural`, `selectordinal` and `select` needs an `other` case.

- The message is read once, when you make the `MessageFormat`. If it's malformed, that throws a
  `SyntaxError` with the line and column.
- Numbers can be `number`, `bigint` or decimal strings, which stay exact. Dates can be `Date` or
  milliseconds. A missing value throws a `TypeError`.

## Tags

`format` keeps `<b>…</b>` as written, unless you pass a function for it, which gets the formatted
content. `formatToParts` returns `openTag` and `closeTag` parts, for building elements yourself.
`{ ignoreTag: true }` treats tags as plain text.

```ts
new MessageFormat("Read the <b>terms</b>", "en").format({
  b: (chunks) => `**${chunks.join("")}**`,
});
// "Read the **terms**"
```

## Your own styles

`formats` names your own number, date and time styles. Each takes `NumberFormat` or `DateTimeFormat`
options. One with a built-in name, such as `short`, changes only the options it sets.

```ts
const prices = new MessageFormat("{total, number, money} on {d, date, day}", "de", {
  formats: {
    number: { money: { style: "currency", currency: "EUR" } },
    date: { day: { dateStyle: "long", timeZone: "Europe/Berlin" } },
  },
});
prices.format({ total: 1234.5, d: new Date("2026-12-10T12:00Z") });
// "1.234,50 € on 10. Dezember 2026"
```

`intl-messageformat`'s argument order, `(message, locale, formats, options)`, works too.

## Differences from intl-messageformat

- A tag without a function is kept as text. There, it throws.
- An unknown number skeleton is a `SyntaxError`. There, it's ignored.
- Mistakes in `formats` throw when you make the `MessageFormat`, not when you format.
- A date in a plain `{d}` is formatted as a short date and time.
