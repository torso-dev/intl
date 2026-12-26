# Torso Intl

Translations for web, Node.js and React Native apps, with Unicode MessageFormat 2.

- **MessageFormat 2**: plurals, gender, numbers, currencies and dates inside messages, in every
  language. It passes Unicode's test suite. MessageFormat 1 messages, as in react-intl, can be converted.
- **React and React Native** components.
- **A command line** that finds messages in your code, exports them for translators (XLIFF, PO or
  JSON), and reports missing, unused and out-of-date translations.
- **Type-checked** message IDs and values.
- **Right-to-left** text that stays in the right order, and language marking for screen readers.
- The same output everywhere: formatting comes from
  [`@torso/format`](https://github.com/torso-dev/intl/tree/main/packages/format), not the browser.

## Install

```sh
npm install @torso/intl @torso/format @torso/intl-data
```

React Native needs [one more package](https://github.com/torso-dev/intl/blob/main/docs/intl/getting-started.md#react-native).

## Use

```tsx
import { createIntl } from "@torso/intl";
import { IntlProvider, useIntl } from "@torso/intl/react";

import { manifest } from "./locales.gen/manifest.js"; // made by `torso-intl compile`

const intl = await createIntl({ manifest, locales: navigator.languages, namespaces: ["common"] });

function Basket({ count }: { count: number }) {
  const { t } = useIntl();
  return <p>{t("basket.items", { count })}</p>; // "3 articles"
}

const app = (
  <IntlProvider intl={intl}>
    <Basket count={3} />
  </IntlProvider>
);
```

In the browser, `createIntl` downloads about 0.8 MB of WebAssembly and 7.6 MB of locale data (both
gzipped). A [smaller data file](https://github.com/torso-dev/intl/blob/main/docs/format/data.md) with
only your languages is usually well under 1 MB.

## Guides

- [Getting started](https://github.com/torso-dev/intl/blob/main/docs/intl/getting-started.md)
- [Writing messages](https://github.com/torso-dev/intl/blob/main/docs/intl/messages.md)
- [Catalogues and languages](https://github.com/torso-dev/intl/blob/main/docs/intl/catalogues.md)
- [React and React Native](https://github.com/torso-dev/intl/blob/main/docs/intl/react.md)
- [Right-to-left text and accessibility](https://github.com/torso-dev/intl/blob/main/docs/intl/rtl-accessibility.md)
- [Command line](https://github.com/torso-dev/intl/blob/main/docs/intl/cli.md)
- [Moving from MessageFormat 1](https://github.com/torso-dev/intl/blob/main/docs/intl/migrating.md)
- [Errors](https://github.com/torso-dev/intl/blob/main/docs/intl/errors.md)
- [API](https://github.com/torso-dev/intl/blob/main/docs/intl/api.md)
- [Rust](https://github.com/torso-dev/intl/blob/main/docs/intl/rust.md)
- [Design](https://github.com/torso-dev/intl/blob/main/docs/intl/design.md)

## Licence

[MIT](https://github.com/torso-dev/intl/blob/main/LICENSE).
