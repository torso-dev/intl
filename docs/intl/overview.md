# Torso Intl

Translations for web, Node.js and React Native apps, with Unicode MessageFormat 2. Messages are
formatted by [Torso Format](../format/platforms.md)'s engine, so they read the same on every device.

- [Getting started](getting-started.md)
- [Writing messages](messages.md): plurals, gender, numbers, dates and markup.
- [Catalogues and languages](catalogues.md): files, loading and fallback.
- [React and React Native](react.md)
- [Right-to-left text and accessibility](rtl-accessibility.md)
- [Command line](cli.md): finding messages in your code, checking them, and exporting for translators.
- [Moving from MessageFormat 1](migrating.md), including from react-intl.

## Limits

- No custom functions in messages yet: only the ones MessageFormat 2 defines.
- The `u:locale` option isn't supported.
- In the browser, the engine is about 0.8 MB gzipped, plus the locale data. See
  [Smaller data files](../format/data.md).
