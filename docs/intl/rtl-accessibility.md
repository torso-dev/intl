# Right-to-left text and accessibility

## Bidi isolation

A value can have a different direction from the sentence around it. Without isolation, an Arabic
user name in an English sentence (or an English product name in a Hebrew one) reorders the
punctuation and words next to it. Torso Intl follows MessageFormat 2's Default Bidi Strategy:

- **`t()` strings.** Each placeholder that needs it is wrapped in Unicode isolates: FSI … PDI for
  strings, and LRI or RLI for values in a known direction. A number formatted in the message's own
  direction isn't wrapped. Direction comes from the locale, never from guessing at the text.
- **`<T>` on the web.** Values become `<bdi dir>` elements instead. Screen readers and copy-paste
  handle these cleanly, where control characters can end up in pasted text.
- **`<T>` on React Native.** Values get the Unicode isolates, which iOS and Android text layout
  honour.
- **`u:dir`.** In a message, `{$name :string u:dir=rtl}` overrides the direction.

`bidi: false` turns isolation off for `t()`, for logs or a UI layer that isolates values itself.

<!-- snippet: examples/intl/react.tsx#rtl -->

```tsx
function Greeting({ customer }: { customer: string }) {
  const { dir } = useIntl();
  // <T> wraps the name in <bdi dir="auto">, so "علي" in an English sentence (or "Zoë" in an
  // Arabic one) keeps its own order and can't pull the punctuation after it across. A message
  // that fell back to another language is wrapped in <span lang="en" dir="ltr">.
  return (
    <p dir={dir}>
      <T id="greeting" values={{ name: customer }} />
    </p>
  );
}
```

<!-- /snippet -->

## Direction and language

- **The page.** `intl.dir` is the UI's direction (`rtl` for Arabic, Hebrew, Persian, Urdu and the
  other RTL scripts, from CLDR's likely scripts). `<IntlProvider>` sets `<html lang dir>` on the
  web, so the page mirrors and screen readers choose the right voice. On React Native, use
  `I18nManager.forceRTL(intl.dir === "rtl")` and restart, as React Native requires.
- **Fallback text.** When a message falls back to another language (a missing French translation
  showing the English), `<T>` wraps it in `<span lang="en">` on the web, and a nested `Text` with
  `accessibilityLanguage` on React Native. VoiceOver, TalkBack and NVDA then pronounce it as
  English rather than reading English words with a French voice. `intl.format(id).locale` tells
  you the same for custom rendering.
- **Pseudo-RTL.** The `ar-XB` pseudo-locale lets you test mirroring before translations exist.

## Writing accessible messages

- **Whole sentences.** Keep each message one sentence or label. Concatenating fragments breaks
  word order in other languages, and breaks screen-reader phrasing.
- **Labels for controls.** Put accessible names (`aria-label`, `accessibilityLabel`) in
  catalogues too.
- **No ASCII art.** Don't put meaning in punctuation or emoji alone: plural and gender variants
  let a message say exactly what's meant.
