# Torso Intl

Identical formatting and translations in every browser, Node.js and React Native.

The built-in `Intl` depends on the browser, the Node.js version and the phone's OS, so the same date
or price can differ between them. These packages bring their own engine and locale data
([ICU4X](https://icu4x.unicode.org) and Unicode CLDR 49), and run the same Rust code everywhere.

| Package                                  | What it's for                                                                 |
| ---------------------------------------- | ----------------------------------------------------------------------------- |
| [`@torso/format`](packages/format)       | Numbers, dates, lists, plurals, sorting and more, with the same API as `Intl` |
| [`@torso/intl`](packages/intl)           | Translations: MessageFormat 2, React components and a command line            |
| [`@torso/intl-data`](packages/intl-data) | The locale data both of them need                                             |

```ts
import { NumberFormat, init } from "@torso/format";

await init(); // loads the engine in the browser

new NumberFormat("fr-FR", { style: "currency", currency: "EUR" }).format("1234.50");
// "1 234,50 €"
```

```tsx
import { useIntl } from "@torso/intl/react";

function Basket({ count }: { count: number }) {
  const { t } = useIntl();
  return <p>{t("basket.items", { count })}</p>; // "3 articles"
}
```

Start with [`@torso/format`](packages/format) to format values, or
[Getting started](docs/intl/getting-started.md) to translate an app. If your output doesn't have to
match across platforms, the browser's own `Intl` is faster and there's nothing to download.

To work on the code, see [CONTRIBUTING.md](CONTRIBUTING.md) and [the design](docs/intl/design.md).

## Licence

[MIT](LICENSE). The locale data is Unicode's, under the
[Unicode licence](packages/intl-data/THIRD_PARTY_NOTICES.txt).
