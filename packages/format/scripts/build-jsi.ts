/**
 * Regenerates the React Native bindings (jsi2) into `src/generated`, read from a host build of
 * torso-format-ffi. ubrn's `generate jsi2 all` also writes a podspec, an Android library and a loader;
 * this package's native code is its own TurboModule, so those go to a scratch directory and only
 * the bindings are kept. The phone binaries (`pnpm build:android`, `pnpm build:ios`) need the NDK
 * or Xcode: see the README.
 *
 * The generated TypeScript is committed so the package typechecks without Rust; CI rebuilds it
 * and fails if it differs.
 *
 *     node scripts/build-jsi.ts
 */
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const pkg = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const root = resolve(pkg, "../..");
const target = process.env["CARGO_TARGET_DIR"] ?? join(root, "target");
const run = (cmd: string, args: string[], cwd = pkg): void => {
  process.stdout.write(`$ ${cmd} ${args.join(" ")}\n`);
  execFileSync(cmd, args, { cwd, stdio: "inherit", env: { ...process.env, RUST_BACKTRACE: "0" } });
};

const ubrn = join(pkg, "node_modules", ".bin", "ubrn");
if (!existsSync(ubrn)) {
  throw new Error("uniffi-bindgen-react-native isn't installed: run pnpm install");
}

run("cargo", ["build", "--locked", "-p", "torso-format-ffi"], root);
const lib = readdirSync(join(target, "debug")).find((f) =>
  /^libtorso_format_ffi\.(so|dylib|dll)$/.test(f),
);
if (!lib) {
  throw new Error("No host build of torso-format-ffi in target/debug");
}

const scratch = join(target, "format-jsi");
rmSync(scratch, { recursive: true, force: true });
mkdirSync(scratch, { recursive: true });
// ubrn reads the library's package.json from where it runs.
cpSync(join(pkg, "package.json"), join(scratch, "package.json"));
const config = join(scratch, "ubrn.config.yaml");
writeFileSync(
  config,
  [
    "rust:",
    `  directory: ${JSON.stringify(root)}`,
    "  manifestPath: crates/torso-format-ffi/Cargo.toml",
    "jsi2:",
    `  ts: ${JSON.stringify(join(scratch, "ts"))}`,
    "  androidTargets: [arm64-v8a, x86_64]",
    '  minIosVersion: "15.1"',
    "  bundleIdPrefix: dev.torso.format",
    "android:",
    `  directory: ${JSON.stringify(join(scratch, "android"))}`,
    "  packageName: dev.torso.format",
    "  apiLevel: 29",
    "ios:",
    `  directory: ${JSON.stringify(join(scratch, "ios"))}`,
    "turboModule:",
    `  entrypoint: ${JSON.stringify(join(scratch, "entry.ts"))}`,
    "",
  ].join("\n"),
);
run(ubrn, ["generate", "jsi2", "all", "--config", config, join(target, "debug", lib)], scratch);
const out = join(pkg, "src/generated");
rmSync(out, { recursive: true, force: true });
cpSync(join(scratch, "ts"), out, { recursive: true });
