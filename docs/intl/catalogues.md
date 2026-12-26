# Catalogues and languages

## The catalogue format

Source and compiled catalogues use the same JSON:

```json
{ "v": 1, "locale": "fr", "ns": "cart", "messages": { "cart.title": "Votre panier" } }
```

- **Messages.** A message is MF2 source, or `{ "message", "description"?, "syntax"? }`. Set
  `"syntax": "mf1"` for an MF1 message.
- **IDs and namespaces.** An ID is 1–256 characters with no control characters. A dotted ID's
  first segment is its namespace (`cart.title` → `cart`), and IDs without a dot go in `common`.
- **Translation state.** The CLI adds `state` and `sourceHash` to translated entries, so it can
  tell when the source changed and a translation needs review.

`torso-intl compile` writes, per locale and namespace:

- **The catalogues.** `<locale>/<ns>.js` (`export default {…}`) and `.json`, holding only the
  messages your code uses, each as canonical MF2, with MF1 converted.
- **`manifest.js`.** The locales, their directions, and a lazy `import()` per namespace. Bundlers
  split on these, so a French user downloads only the French chunks they open.
- **`keys.d.ts`.** Message IDs and their argument names, for type-checked `t()` calls.

Every catalogue is validated when loaded. A catalogue larger than 8 MB, a message longer than
64 KB, an unknown format version or an invalid ID is rejected. Messages are parsed on first use
and then cached, so a large catalogue costs nothing for screens that aren't shown.

## Negotiation and fallback

`createIntl({ locales })` takes what the user asked for, best first (`navigator.languages`, a
saved choice, `Accept-Language`):

- **The best match.** Each requested locale is tried through its CLDR fallback chain, then by
  language and script. So `fr-BE` takes `fr`, `pt-AO` takes `pt-PT`, and `es-MX` takes `es-419`,
  but `zh-TW` never takes `zh-CN`.
- **The lookup chain.** Messages are looked up in the chosen locale, its CLDR parents, then the
  source locale. A message missing from a translation shows the source text, marked with the
  source `lang` ([Accessibility](rtl-accessibility.md)).
- **A broken translation** is skipped for the next locale's, with a `bad-message` error.

<!-- snippet: examples/intl/setup.ts#switch -->

```ts
await intl.load("checkout"); // another namespace, for every locale in the chain

const ar = await intl.withLocale("ar"); // a new Intl with the same namespaces loaded
ar.dir; // "rtl"
// `intl` keeps working until you swap in `ar`, so the UI never shows a half-loaded language.
```

<!-- /snippet -->

`intl.load("checkout")` loads a namespace for every locale in the chain. Already loaded
namespaces are skipped, so call it on route change.

## Loading catalogues yourself

`createIntl({ catalogues })` and `intl.add(catalogue)` take catalogue objects, from your bundle, a
CDN or a CMS. Their structure and size are checked, and markup in them only reaches the components you
choose. But a catalogue can still say anything, so load them only from somewhere you trust.

## Pseudo-locales

`torso-intl compile --pseudo` adds two locales made from the source catalogue:

- **`en-XA`**: `[Ŷöûûŕ ƀåššķéţ]`, accented, about 35% longer, and bracketed, to find hard-coded
  text and clipping.
- **`ar-XB`**: the source text, mirrored in an RTL locale, to find layout that doesn't flip.

Pseudo-localisation only changes text, so placeholders, plurals and markup still work.
