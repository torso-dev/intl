# TypeScript API

Generated from the TSDoc in `packages/intl/src`.

<!-- gen: api:intl-ts -->

## @torso/intl

### Intl

```ts
new Intl(bundle: IntlBundle, locale: string, options: IntlOptions): Intl
```

Translated messages for one locale (with its fallbacks), from catalogues. Make one with
`createIntl`; switch language with `Intl.withLocale`, which makes another.

| Member             | Signature                                                                    | Description                                                                                                                                                                                                          |
| ------------------ | ---------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `locale`           | `locale: string`                                                             | The negotiated locale: what the UI is in.                                                                                                                                                                            |
| `locales`          | `locales: readonly string[]`                                                 | Where messages are looked up, in order: the locale, its CLDR parents, the source locale.                                                                                                                             |
| `dir`              | `dir: "ltr" \| "rtl"`                                                        | The UI's direction: put it on the root element (`&lt;html dir>`).                                                                                                                                                    |
| `t`                | `t<K extends MessageId>(id: K, values?: ValuesOf<K>): string`                | Formats a message as a string. A missing message formats as `{id}` and is reported.                                                                                                                                  |
| `format`           | `format<K extends MessageId>(id: K, values?: ValuesOf<K>): FormattedMessage` | Formats a message, keeping its parts, direction and source locale.                                                                                                                                                   |
| `has`              | `has(id: string): boolean`                                                   | Whether any locale in the chain has the message.                                                                                                                                                                     |
| `add`              | `add(catalogue: CatalogueData): void`                                        | Adds a catalogue for one of `locales`. Its messages win over earlier ones.                                                                                                                                           |
| `load`             | `load(...namespaces: string[]): Promise<void>`                               | Loads namespaces for every locale in the chain that the manifest has. Already loaded ones are skipped, so call it freely (on route change, say).                                                                     |
| `loadedNamespaces` | `loadedNamespaces(): string[]`                                               | Namespaces loaded so far, for each locale.                                                                                                                                                                           |
| `withLocale`       | `withLocale(locales: string \| readonly string[]): Promise<Intl>`            | An `Intl` for other locales, with the same options (the manifest and the catalogues given to `createIntl`) and the namespaces loaded here. The original keeps working, so a UI can switch when the new one is ready. |

### IntlError

```ts
new IntlError(code: IntlErrorCode, message: string, options?: { cause?: unknown; } | undefined): IntlError
```

An error from Torso Intl, with a stable `IntlErrorCode`.

| Member | Signature             | Description               |
| ------ | --------------------- | ------------------------- |
| `code` | `code: IntlErrorCode` | Why: see `IntlErrorCode`. |

### createIntl

```ts
createIntl(options: IntlOptions = {}): Promise<Intl>
```

Negotiates a locale from the manifest (and `catalogues`), loads its namespaces and resolves
when messages are ready. On the web this waits for Format's engine (`init()`) first.

### defineMessages

```ts
defineMessages<const M extends Record<string, { message: string; description?: string }>>(messages: M): { readonly [K in keyof M]: K }
```

Declares messages in code, with their source text and a note for translators.
`torso-intl extract` reads these into the source locale's catalogue; at run time this returns
the IDs, so `t(messages.items)` stays type-checked.

### direction

```ts
direction(locale: string): "ltr" | "rtl"
```

`ltr` or `rtl`, from the locale's script (`ar`, `he`, `fa`, `ur` are `rtl`).

### fallbackChain

```ts
fallbackChain(locale: string): string[]
```

The CLDR fallback chain for a locale: `en-AU` → `["en-AU", "en-001", "en"]`.

### formatMessage

```ts
formatMessage(source: string, locales: string | readonly string[], values?: MessageValues, options: { bidi?: boolean } = {}): FormattedMessage
```

Formats one MessageFormat 2 message that isn't in a catalogue (from a CMS, say). Prefer
catalogues: they're checked at build time.

### negotiate

```ts
negotiate(requested: string | readonly string[], available: readonly string[]): string | undefined
```

The best of `available` for `requested` (best first), by CLDR fallback and likely scripts.

### CatalogueData

```ts
interface CatalogueData
```

A compiled catalogue: one locale's (and usually one namespace's) messages as MF2 source. This
is the JSON `torso-intl compile` writes, and what `Intl.add` takes.

| Member     | Signature                                                                                 | Description                                              |
| ---------- | ----------------------------------------------------------------------------------------- | -------------------------------------------------------- |
| `v`        | `v: 1`                                                                                    | The format version: 1.                                   |
| `locale`   | `locale: string`                                                                          | The locale, BCP 47.                                      |
| `ns`       | `ns?: string`                                                                             | The namespace, when catalogues are split by feature.     |
| `messages` | `messages: Readonly<Record<string, string \| { message: string; description?: string }>>` | Message ID to MF2 source, or `{ message, description }`. |

### FormattedMessage

```ts
interface FormattedMessage
```

A formatted message from a catalogue.

| Member   | Signature                         | Description                                                               |
| -------- | --------------------------------- | ------------------------------------------------------------------------- |
| `text`   | `text: string`                    | The message as a string, with Unicode bidi isolates unless `bidi: false`. |
| `parts`  | `parts: readonly MessagePart[]`   | The message as parts, for rendering markup and isolation yourself.        |
| `dir`    | `dir: "ltr" \| "rtl"`             | The message's own direction (that of the locale it's written in).         |
| `locale` | `locale?: string`                 | The locale whose catalogue had the message; `undefined` when none did.    |
| `errors` | `errors: readonly MessageError[]` | What went wrong, if anything.                                             |

### IntlOptions

```ts
interface IntlOptions
```

How an `Intl` is made.

| Member       | Signature                                 | Description                                                                                                                                                                             |
| ------------ | ----------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `manifest`   | `manifest?: Manifest`                     | Every locale and its catalogues' loaders, from `torso-intl compile`.                                                                                                                    |
| `catalogues` | `catalogues?: readonly CatalogueData[]`   | Catalogues to start with, for apps that bundle them or load them their own way.                                                                                                         |
| `locales`    | `locales?: string \| readonly string[]`   | What the user asked for, best first: `navigator.languages`, a saved choice, the `Accept-Language` header's tags. Defaults to the manifest's source locale.                              |
| `namespaces` | `namespaces?: readonly string[]`          | Namespaces to load before `createIntl` resolves (default: `["common"]` where it exists).                                                                                                |
| `bidi`       | `bidi?: boolean`                          | Wrap placeholders in Unicode bidi isolates in `t()`'s strings (default `true`), as the MessageFormat 2 spec requires for plain text. Turn off only where the UI isolates values itself. |
| `onError`    | `onError?: (error: MessageError) => void` | Called for every formatting problem (a missing message, a bad argument).                                                                                                                |
| `strict`     | `strict?: boolean`                        | Throw an `IntlError` (`strict`) on any formatting problem instead. For tests.                                                                                                           |

### Manifest

```ts
interface Manifest
```

What `torso-intl compile` writes in `manifest.js`: every locale and how to load it.

| Member    | Signature                                                                                                                                                             | Description                                          |
| --------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------- |
| `v`       | `v: 1`                                                                                                                                                                | The format version: 1.                               |
| `source`  | `source: string`                                                                                                                                                      | The locale the app is written in; the last fallback. |
| `locales` | `locales: Readonly< Record< string, { dir: "ltr" \| "rtl"; namespaces: Readonly< Record<string, () => Promise<{ default: CatalogueData } \| CatalogueData>> >; } > >` | Each locale's direction and its namespaces' loaders. |

### MessageError

```ts
interface MessageError
```

A problem met while formatting one message. The output was still produced, with fallbacks.

`code` is one of the spec's (`unresolved-variable`, `unknown-function`, `bad-operand`,
`bad-option`, `bad-selector`, `bad-variant-key`, `message-function-error`) or Torso Intl's:
`missing-message` (no locale has the ID) and `bad-message` (a locale's translation doesn't parse,
so the next locale's was used).

| Member    | Signature         | Description                                          |
| --------- | ----------------- | ---------------------------------------------------- |
| `code`    | `code: string`    | The error code.                                      |
| `message` | `message: string` | What went wrong, in English, for logs.               |
| `id`      | `id?: string`     | The message ID, when formatting from a catalogue.    |
| `locale`  | `locale?: string` | The locale the message came from, when it was found. |

### MessagePart

```ts
interface MessagePart
```

One piece of a formatted message.

- `text`: the message's own text.
- `string`, `number`, `datetime`: a formatted value; `name` is its variable.
- `fallback`: a value that couldn't be formatted, shown as `{$name}`.
- `markup`: a tag (`{#link}`, `{/link}`, `{#br/}`); `name` is the tag, `kind` says which.

| Member    | Signature                                                                      | Description                                                                             |
| --------- | ------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------- |
| `type`    | `type: "text" \| "string" \| "number" \| "datetime" \| "fallback" \| "markup"` | What the part is.                                                                       |
| `value`   | `value: string`                                                                | The text (`""` for markup; the source, without braces, for a fallback).                 |
| `name`    | `name?: string`                                                                | The variable a value came from, or the markup tag.                                      |
| `kind`    | `kind?: "open" \| "close" \| "standalone"`                                     | For markup: `open`, `close` or `standalone`.                                            |
| `options` | `options?: Readonly<Record<string, string>>`                                   | For markup: its options, as strings.                                                    |
| `dir`     | `dir?: "ltr" \| "rtl" \| "auto"`                                               | For values: their direction, so a UI can isolate them (`&lt;bdi dir>`).                 |
| `isolate` | `isolate?: boolean`                                                            | For values: `u:dir` asked for isolation even where the direction matches the message's. |
| `id`      | `id?: string`                                                                  | For values: `u:id`, when set.                                                           |

### Messages

```ts
interface Messages
```

The message IDs and argument types an app's catalogues define. `torso-intl compile` writes a
`keys.d.ts` that adds to this interface, which makes `t("cart.items", { count })` type-checked;
without it, any string is an ID.

### MessageValues

```ts
type MessageValues
```

A message's arguments by name.

### IntlErrorCode

```ts
type IntlErrorCode =
  | "syntax-error"
  | "variant-key-mismatch"
  | "missing-fallback-variant"
  | "missing-selector-annotation"
  | "duplicate-declaration"
  | "duplicate-option-name"
  | "duplicate-variant"
  | "too-complex"
  | "catalogue"
  | "locale"
  | "data"
  | "not-supported"
  | "strict";
```

Why Torso Intl stopped:

- `syntax-error`: a message isn't MessageFormat 2 (or MF1, where MF1 was asked for).
- `variant-key-mismatch`, `missing-fallback-variant`, `missing-selector-annotation`,
  `duplicate-declaration`, `duplicate-option-name`, `duplicate-variant`, `too-complex`: a
  message parses but breaks a data model rule.
- `catalogue`: a catalogue is malformed, too large, or from a newer format version.
- `locale`: a locale tag isn't valid BCP 47, or no catalogue matches.
- `data`: Format's data pack isn't loaded (on the web, `init()` hasn't finished).
- `not-supported`: this engine lacks a build-time function (the web engine can't compile).
- `strict`: a message had formatting errors and `strict` mode is on.

### MessageId

```ts
type MessageId = [keyof Messages] extends [never] ? string : keyof Messages & string;
```

A message ID: those in `Messages` once `keys.d.ts` is included, else any string.

### MessageValue

```ts
type MessageValue = number | bigint | string | Date | null | undefined;
```

A message argument: numbers (and bigints and decimal strings, which format exactly), dates,
and strings. `null` and `undefined` format as an empty string.

### ValuesOf

```ts
type ValuesOf = K extends keyof Messages
  ? Messages[K] extends Record<string, never>
    ? MessageValues | undefined
    : Messages[K]
  : MessageValues | undefined;
```

The arguments for message `K`.

## @torso/intl/react

### IntlProvider

```ts
IntlProvider(__0: IntlProviderProps): React.JSX.Element
```

Makes `intl` available to `useIntl()` and `&lt;T>` below it.

### T

```ts
T<K extends MessageId>({ id, values, components }: TProps<K>): ReactNode
```

A translated message, with its markup rendered by `components` and its values isolated. When
the message came from a fallback locale (a missing translation), it's marked with that
language so assistive technology reads it correctly.

### useIntl

```ts
useIntl(): UseIntl
```

The nearest provider's `Intl`. Throws outside an `IntlProvider`.

### IntlProviderProps

```ts
interface IntlProviderProps
```

Props for `IntlProvider`.

| Member     | Signature              | Description                                                                                                                                                     |
| ---------- | ---------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `intl`     | `intl: Intl`           | From `createIntl`. Pass a new one (from `intl.withLocale`) to switch language.                                                                                  |
| `document` | `document?: boolean`   | Web only: keep `&lt;html lang dir>` in step with the locale (default `true` in a browser), so screen readers pick the right voice and the page mirrors for RTL. |
| `children` | `children?: ReactNode` | The app.                                                                                                                                                        |

### TProps

```ts
type TProps
```

Props for `T`.

| Member       | Signature                                                | Description                                                                              |
| ------------ | -------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| `id`         | `id: K`                                                  | The message ID.                                                                          |
| `values`     | `values?: ValuesOf<K>`                                   | The message's arguments.                                                                 |
| `components` | `components?: Readonly<Record<string, MarkupComponent>>` | Components for the message's markup, by tag name. A tag without one renders its content. |

### UseIntl

```ts
interface UseIntl
```

What `useIntl` returns.

| Member   | Signature                | Description                           |
| -------- | ------------------------ | ------------------------------------- |
| `intl`   | `intl: Intl`             | The `Intl` from the nearest provider. |
| `t`      | `t: Intl["t"]`           | `intl.t`, bound.                      |
| `format` | `format: Intl["format"]` | `intl.format`, bound.                 |
| `locale` | `locale: string`         | The UI's locale.                      |
| `dir`    | `dir: "ltr" \| "rtl"`    | The UI's direction.                   |

### MarkupComponent

```ts
type MarkupComponent =
  | ReactElement
  | ((children: ReactNode, options: Readonly<Record<string, string>>) => ReactNode);
```

Renders a message's markup: an element to clone with the tag's content as its children
(`&lt;a href="/terms" />`), or a function given the content and the tag's options. Options come
from translators: don't spread them onto elements unchecked (a `href` could be `javascript:`).
<!-- /gen -->
