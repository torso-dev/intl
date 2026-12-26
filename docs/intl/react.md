# React and React Native

`@torso/intl/react` works in both.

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

## `useIntl`

`useIntl()` returns `{ t, format, locale, dir, intl }` from the nearest `<IntlProvider>`:

<!-- snippet: examples/intl/react.tsx#t -->

```tsx
import { useIntl } from "@torso/intl/react";

function Shop({ onLanguage }: { onLanguage: (locale: string) => void }) {
  const { t, locale } = useIntl();
  return (
    <header>
      <h1>{t("shop.title")}</h1>
      <button type="button" onClick={() => onLanguage(locale === "fr" ? "en" : "fr")}>
        {t("language.switch")}
      </button>
    </header>
  );
}
```

<!-- /snippet -->

## `<T>` and markup

`<T id values components>` renders a message. Each markup tag (`{#link}…{/link}`, `{#br/}`) is
rendered by the component you give for it: an element, which is cloned with the tag's content as
its children, or a function `(children, options) => node`. A tag with no component renders just
its content, and nothing in a translation can become HTML.

<!-- snippet: examples/intl/react.tsx#components -->

```tsx
import { T } from "@torso/intl/react";

// "Read the {#link}terms{/link}, {$name}." Tags render through your components; one without a
// component renders its content as text, never as HTML.
const terms = (
  <T
    id="terms"
    values={{ name }}
    components={{
      link: <a href="/terms" />,
      b: (children) => <strong>{children}</strong>,
    }}
  />
);
// <a href="/terms">terms</a> … <bdi dir="auto">Zoë</bdi>
```

<!-- /snippet -->

Markup options come from translators. Don't spread them onto elements unchecked: an `href` could
be `javascript:`.

## Switching language

`intl.withLocale(locales)` resolves to a new `Intl` with the same namespaces loaded. Pass it to
`<IntlProvider>`, and everything below re-renders in the new language. The old one keeps working
until then, so there's no flash of untranslated text.

## React Native

The same module works, and there's nothing to download, so `createIntl` resolves at once. To set the
app's direction, see [Right-to-left text and accessibility](rtl-accessibility.md).
