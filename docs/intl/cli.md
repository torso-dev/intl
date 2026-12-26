# Command line

`torso-intl` comes with `@torso/intl`: run it with `npx torso-intl`. It needs Format's native engine for
Node.js, so it runs on [these platforms](../format/platforms.md#nodejs).

## Configuration

`torso-intl.config.json`, found by walking up from the working directory, or given with
`--config`:

```json
{
  "sourceLocale": "en",
  "locales": ["en", "fr", "pl", "ar"],
  "catalogues": "locales/{locale}/{ns}.json",
  "include": ["src/**/*.{ts,tsx}"],
  "exclude": ["**/*.test.*"],
  "out": "src/locales.gen",
  "defaultNamespace": "common",
  "pseudo": false
}
```

- **Locales and names.** Locales are canonical BCP 47 tags. Namespaces are 1–64 letters, digits,
  `_` or `-`.
- **Paths** are relative to the config file, and the CLI never writes outside its directory.
- **Unknown keys** are an error, so a typo doesn't go unnoticed.

## Commands

| Command                                                          | What it does                                                                                                                                                                                                                                                              |
| ---------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `extract`                                                        | Reads `t("id")`, `.t("id")`, `.format("id")`, `<T id="id">` and `defineMessages({...})` from your TS/TSX (with oxc) into the source catalogues. Adds and updates, never deletes. Warns about IDs that aren't literals                                                     |
| `check`                                                          | Syntax and data-model errors; IDs the code uses that the source lacks; missing, unused and stale translations; arguments a translation uses that the source doesn't; plural categories a locale doesn't have or needs                                                     |
| `compile`                                                        | Writes `<out>/<locale>/<ns>.{js,json,d.ts}`, `manifest.js` (lazy `import()` per namespace), `manifest.d.ts` and `keys.d.ts`. Keeps only the IDs the code uses (`--keep-unused` keeps all); a broken translation is left out with a warning, a broken source message fails |
| `sync export --locale fr [--format xliff\|po\|json] [--out dir]` | One file per locale for translators: XLIFF 2.0 (one `<file>` per namespace, notes from descriptions), gettext PO (`msgctxt` = ID, `#, fuzzy` for review), or flat JSON                                                                                                    |
| `sync import <file> [--locale fr]`                               | Reads `.xlf`, `.po` or `.json` back. Only IDs in the source are taken, every message is validated, and each records the `sourceHash` of the source it translates                                                                                                          |
| `convert [files…]`                                               | Rewrites `"syntax": "mf1"` entries as MF2 ([Migrating](migrating.md)); `--from formatjs <file> --locale l [--ns ns]` imports a react-intl / formatjs messages file                                                                                                        |
| `pseudo [--style accented\|rtl]`                                 | Writes `en-XA` and `ar-XB` catalogues beside the source ones                                                                                                                                                                                                              |

Options: `--check` (write nothing; exit 1 if anything would change: for CI), `--strict` (`check`
fails on warnings too), `--format json` (machine-readable `check` output), `--pseudo` (`compile`
also writes the pseudo-locales), `--cwd`, `--config`, `--help`, `--version`.

## In CI

```sh
npx torso-intl extract --check   # catalogues match the code
npx torso-intl check             # exit 1 on errors
npx torso-intl compile --check   # compiled output is committed and current
```

## Translation state

`sync import` marks entries `translated` (or `needs-review`, from PO `fuzzy` or XLIFF state) and
stores the source message's hash. When the source text changes later, `check` reports the
translation as stale, and `sync export` sends it out again marked for review (XLIFF `initial`
with the old target, PO `fuzzy`). Some state is lost in the round trip: XLIFF `reviewed` comes
back as `translated`, PO has no "final" state, and flat JSON has no state at all.

## Safety

The CLI treats translators' files as untrusted input:

- **XML.** The XLIFF reader rejects `DOCTYPE` and `ENTITY` declarations, so no entity expansion
  is possible. It also caps input at 32 MB and limits nesting.
- **Generated code.** Every string in the code `compile` writes is emitted through
  `JSON.stringify`.
- **Paths.** Locale and namespace names are validated before they become file names.
