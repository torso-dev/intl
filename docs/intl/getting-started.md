# Getting started

## 1. Install

```sh
npm install @torso/intl @torso/format @torso/intl-data
```

### React Native

Also install the library that loads the native code, then run `pod install` and rebuild the app:

```sh
npm install @ubjs/react-native@0.31.0-8
```

All four packages must be in the app's own `package.json`, because React Native only links native code
from packages listed there. You need the New Architecture, and Android 10 (API 29) or iOS 15.1 or
later.

## 2. Write the source catalogue

Messages live in one JSON file per language and namespace, `locales/<locale>/<namespace>.json`. A
namespace is a group of messages that load together. Each message is
[MessageFormat 2](messages.md) text, or an object with a note for translators:

```json
{
  "v": 1,
  "locale": "en",
  "ns": "cart",
  "messages": {
    "cart.title": "Your basket",
    "cart.items": {
      "message": ".input {$count :integer}\n.match $count\n0 {{Your basket is empty}}\none {{{$count} item}}\n* {{{$count} items}}",
      "description": "Badge on the basket icon; count is a whole number"
    }
  }
}
```

You can also declare messages in code with `defineMessages`, and `torso-intl extract` writes
them into the source catalogue:

<!-- snippet: examples/intl/catalogue.ts#define -->

```ts
import { defineMessages } from "@torso/intl";

// `torso-intl extract` reads these into the source locale's catalogue, with the descriptions as
// notes for translators. At run time it returns the IDs.
const messages = defineMessages({
  "cart.items": {
    message: ".input {$count :integer}\n.match $count\none {{{$count} item}}\n* {{{$count} items}}",
    description: "Badge on the basket icon",
  },
  "cart.empty": { message: "Your basket is empty" },
});

const badge = (count: number) =>
  count === 0 ? intl.t(messages["cart.empty"]) : intl.t(messages["cart.items"], { count });
```

<!-- /snippet -->

## 3. Configure and compile

`torso-intl.config.json` at the project root:

```json
{
  "sourceLocale": "en",
  "locales": ["en", "fr", "ar"],
  "catalogues": "locales/{locale}/{ns}.json",
  "include": ["src/**/*.{ts,tsx}"],
  "out": "src/locales.gen"
}
```

```sh
npx torso-intl extract   # adds the messages in your code to the source catalogue
npx torso-intl check     # reports broken, missing, unused and out-of-date messages
npx torso-intl compile   # writes src/locales.gen
```

`compile` keeps only the messages your code uses. It also writes `keys.d.ts`, which type-checks calls
such as `t("cart.items", { count })`.

## 4. Format

<!-- snippet: examples/intl/setup.ts#create -->

```ts
import { createIntl } from "@torso/intl";

// What `torso-intl compile` writes in manifest.js: each locale's direction and lazy loaders.
const manifest: Manifest = {
  v: 1,
  source: "en",
  locales: {
    en: { dir: "ltr", namespaces: { common: () => import("./locales/en/common.js") } },
    fr: { dir: "ltr", namespaces: { common: async () => fr } },
    ar: { dir: "rtl", namespaces: { common: () => import("./locales/ar/common.js") } },
  },
};

const intl = await createIntl({
  manifest,
  locales: navigator.languages, // or a saved choice, or Accept-Language's tags
  namespaces: ["common"], // loaded before createIntl resolves
});
intl.locale; // "fr" for a browser set to fr-CA
intl.locales; // ["fr", "en"]: where messages are looked up, in order
intl.dir; // "ltr"
```

<!-- /snippet -->

<!-- snippet: examples/intl/setup.ts#format -->

```ts
intl.t("cart.items", { count: 3 }); // "3 articles"
intl.t("greeting", { name: "Zoë" }); // "Bonjour ⁨Zoë⁩ !": values isolated with FSI…PDI
intl.t("delivery", { date: new Date(2026, 11, 3) }); // "Livraison le 3 décembre 2026"
```

<!-- /snippet -->

In React:

<!-- snippet: examples/intl/react.tsx#provider -->

```tsx
import { IntlProvider } from "@torso/intl/react";
import { useState } from "react";

function App() {
  const [intl, setIntl] = useState(initial);
  // Switching language: make the new Intl, then swap it in. The provider also keeps
  // <html lang dir> in step, so screen readers change voice and the page mirrors for RTL.
  const choose = async (locale: string) => setIntl(await intl.withLocale(locale));
  return (
    <IntlProvider intl={intl}>
      <Shop onLanguage={choose} />
    </IntlProvider>
  );
}
```

<!-- /snippet -->

Next: [Writing messages](messages.md), [Catalogues and languages](catalogues.md) and
[Right-to-left text and accessibility](rtl-accessibility.md).
