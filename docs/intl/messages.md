# Writing messages

Messages are written in
[Unicode MessageFormat 2](https://www.unicode.org/reports/tr35/tr35-messageFormat.html). This page
covers what most apps need; the specification has the full rules.

## Text and placeholders

```text
Hello {$name}!
You have {$count :integer} new messages.
Total: {$amount :currency currency=EUR}
Shipped {$when :date length=long}
```

Write `\{`, `\}` and `\\` for literal braces and backslashes. Leading and trailing whitespace in a
simple message is kept.

## Plurals, ordinals and gender

Declare the selector with a function, then `.match` on it. Keys are exact values (`0`, `1`),
CLDR plural categories (`zero`, `one`, `two`, `few`, `many`, `other`), or `*`, which matches
anything and must always be there.

```text
.input {$count :integer}
.match $count
0   {{Your basket is empty}}
one {{{$count} item}}
*   {{{$count} items}}
```

An exact key beats a category, and a category beats `*`. Each language needs its own
categories: Polish uses `one`, `few` and `many`, and Arabic uses all six. `torso-intl check` warns
when a translation lacks a category its locale uses.

For ordinals, use `{$n :number select=ordinal}`, which gives `1st`, `2nd`, `3rd` and so on in
English. For gender and other choices, use `:string`:

```text
.input {$gender :string}
.input {$count :integer}
.match $gender $count
female one {{She has one cat}}
female *   {{She has {$count} cats}}
*      one {{They have one cat}}
*      *   {{They have {$count} cats}}
```

`.local` names a computed value: `.local $others = {$count :offset subtract=1}`.

## Functions

| Function                      | Options                                                                                                                                  |
| ----------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `:number`, `:integer`         | `select`, `signDisplay`, `useGrouping`, `minimumFractionDigits`, `maximumFractionDigits`, significant digits, `roundingMode`, `notation` |
| `:percent`                    | the value is multiplied by 100, and selection uses that                                                                                  |
| `:currency`                   | `currency` (ISO 4217, required), `currencyDisplay`, `currencySign`, `fractionDigits`                                                     |
| `:unit`                       | `unit` (CLDR unit, required), `unitDisplay` (preview: the spec marks `:unit` Draft)                                                      |
| `:offset`                     | `add` or `subtract`: MF1's plural `offset:`                                                                                              |
| `:date`, `:time`, `:datetime` | `fields`/`length`, `precision`, `dateFields`/`dateLength`/`timePrecision`, `timeZoneStyle`, `timeZone`, `calendar` (Draft in the spec)   |
| `:string`                     | selection by exact (NFC) match                                                                                                           |

`Intl.NumberFormat`'s and `Intl.DateTimeFormat`'s option names work too.

Arguments are numbers, `bigint`s and decimal strings (formatted exactly, never through a float),
`Date`s, and strings. A date literal is an ISO 8601 string. Without an offset it's a wall-clock
time shown as written. With `Z` or `±HH:MM` it's an instant, shown in the default time zone or
`timeZone`.

## Markup

```text
Read the {#link}terms{/link}.{#br/}
```

Markup never becomes HTML. It comes out as parts, and `<T>` renders each tag through a component
you give it ([React](react.md)). A tag without a component renders just its content.

## Formatting errors

Formatting never throws. A problem is reported to `onError`, and the placeholder shows the spec's
fallback (`{$name}`, `{|literal|}`):

| Code                     | When                                                                    |
| ------------------------ | ----------------------------------------------------------------------- |
| `unresolved-variable`    | an argument wasn't passed                                               |
| `unknown-function`       | `{$x :nope}`                                                            |
| `bad-operand`            | the value doesn't suit the function: `{$name :number}` with `"Ada"`     |
| `bad-option`             | an option's value is invalid: `minimumFractionDigits=lots`              |
| `bad-selector`           | the value can't select: `.match` on a `:currency` value                 |
| `bad-variant-key`        | a key a numeric selector can't use: `.match $n` with key `few-ish`      |
| `message-function-error` | a function failed for another reason                                    |
| `missing-message`        | no locale in the chain has the ID; shows `{id}`                         |
| `bad-message`            | a locale's translation doesn't parse; the next locale's message is used |

`strict: true` makes these throw instead, which is useful in tests.
