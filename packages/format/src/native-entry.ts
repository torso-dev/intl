// The loader uniffi-bindgen-react-native's `generate jsi2 all` writes, kept by hand because this
// package's podspec and Android library are hand-written (see ubrn.config.yaml).
// The player must be a direct dependency of the app: autolinking reads only
// the app's package.json, so a transitive @ubjs/react-native never installs.
// oxlint-disable-next-line import/no-unassigned-import -- installs `globalThis.uniffi`
import "@ubjs/react-native";
import fast from "./NativeFormat";

// Load-bearing order: imports are hoisted, so the guard runs after the
// generated index has initialized every module (checksums and vtables) but
// before any of them opens the library, whose getters are lazy.
if (typeof (globalThis as { uniffi?: unknown }).uniffi === "undefined") {
  throw new Error(
    "@ubjs/react-native must be a direct dependency of the app; add it and re-run pod install",
  );
}

// `globalThis.__torsoFormatFast` (src/index.native.ts reads it). Once per runtime: a Metro reload
// gets a new runtime, and so a new install.
if (!("__torsoFormatFast" in globalThis)) {
  fast.installFastPath();
}

export * from "./generated";
export { default } from "./generated";
