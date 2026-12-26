# Browsers, Node.js and React Native

The same Rust code and locale data run everywhere, so the output is the same. Only loading differs.

## Browsers

Call `init()` once before you format anything. It downloads the engine and the data file.

```ts
import { init } from "@torso/format";

await init();
```

Both files are found with `new URL(…, import.meta.url)`, which Vite, webpack 5, Rollup and esbuild
understand. With Vite, add both packages to `optimizeDeps.exclude`; otherwise its pre-bundling breaks
the URLs.

`init()` takes these options:

| Option         | What it does                                                                                         |
| -------------- | ---------------------------------------------------------------------------------------------------- |
| `wasm`         | The engine: a URL, `Response`, bytes or `WebAssembly.Module`                                         |
| `pack`         | The data file: a URL, `Response` or bytes. Use it for a [smaller file](data.md)                      |
| `hostDefaults` | Whether to use the browser's locale, time zone and 12 or 24-hour clock by default. `true` unless set |

## Node.js

The engine is a native library with the data built in, so it's ready as soon as you import it. It
comes from an optional dependency for your platform: Linux (x64 and arm64, glibc), macOS (Intel and
Apple silicon) or Windows (x64).

On any other platform, or if you install without optional dependencies, the WebAssembly engine is used
instead, with a `TORSO_FORMAT_WASM_FALLBACK` warning. That one needs `await init()`, so call it if your
code might run there.

To choose WebAssembly yourself, set `TORSO_FORMAT_WASM=1`, or import `@torso/format/wasm-api`.
`backend()` says which engine is in use.

Node's own `Intl` is several times faster at formatting single values. For a whole column, use
`formatMany`, which makes one call to the engine:

```ts
new NumberFormat("en").formatMany([1, 2, 3]); // ["1", "2", "3"]
```

## React Native

The app must list `@torso/format`, `@torso/intl-data` and `@ubjs/react-native` in its own
`package.json`, because React Native only links native code from packages listed there. Without one of
them, Format throws as it loads and says which to add.

The data file is part of the app and is read as needed, so there's nothing to load at start-up.

Android's 24-hour clock setting is separate from the locale, and `Intl` may not report it. If your app
follows it, read it in native code (`DateFormat.is24HourFormat`) and pass it in:

```ts
import { setDevicePreferences } from "@torso/format";

setDevicePreferences({ hourCycle: is24Hour ? "h23" : "h12" });
```

## Replacing the global Intl

```ts
import { install } from "@torso/format/intl";

install(); // in the browser, after `await init()`
(1234.5).toLocaleString("fr-FR"); // now from Torso Format
```

- `install()` replaces the `Intl` constructors, `toLocaleString` and its variants, and `localeCompare`.
- `polyfill()` adds only what the runtime doesn't have.
- `uninstall()` puts everything back.

This affects every library in the app, so call it first, before anything keeps a formatter.
