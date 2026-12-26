# Moving from MessageFormat 1

Torso Intl can read ICU MessageFormat 1 (MF1), the syntax react-intl and FormatJS use, and convert it to
MessageFormat 2 (MF2) with the same meaning.

## Keep MF1 for now

Mark entries `"syntax": "mf1"`, and `compile` converts them:

```json
{
  "inbox": {
    "message": "{n, plural, =0 {No messages} one {# message} other {# messages}}",
    "syntax": "mf1"
  }
}
```

## Convert for good

```sh
npx torso-intl convert locales/*/*.json                                    # MF1 entries → MF2
npx torso-intl convert --from formatjs lang/fr.json --locale fr --ns common  # a react-intl file
```

MF1 nests `plural` and `select` anywhere. MF2 has one `.match` at the top, so the selectors are
hoisted and the surrounding text is copied into each variant:

```text
You have {n, plural, offset:1 =0 {no friends} one {{name} and # other} other {{name} and # others}}.
```

becomes

```text
.local $n_exact = {$n :number select=exact}
.local $n_plural = {$n :offset subtract=1}
.match $n_exact $n_plural
0 * {{You have no friends.}}
* one {{You have {$name} and {$n_plural} other.}}
* * {{You have {$name} and {$n_plural} others.}}
```

## What changes

The conversion rules:

- **Keys and selectors.** `other` becomes the catch-all `*`, `=N` an exact key, and
  `selectordinal` `select=ordinal`.
- **Number and date styles.** Named styles and skeletons become the equivalent options.
- **Tags.** `<b>…</b>` becomes markup `{#b}…{/b}`, never HTML.
- **Plain numbers.** A bare `{n}` holding a number is formatted for the locale (`1,000`), where
  MF1's `{n}` printed `String(n)` (`1000`). This is the only change in output.
- **What doesn't convert.** These are reported, and the entry is left unchanged:
  - positional arguments (`{0}`), which MF2 names can't express;
  - `scale/` in skeletons;
  - `selectordinal` with `offset:`;
  - a message that expands to more than 256 variants.
