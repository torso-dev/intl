// The host's Node-style platform triple and the file names of the Torso Format native library,
// shared by the scripts that build it (`build-node.ts`) and generate its bindings (`ubrn-node.ts`).
// The triple logic matches @ubjs/node's `resolveLibPath`, which picks the platform package at
// runtime: `@torso/format-<triple>`.
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const root = join(dirname(fileURLToPath(import.meta.url)), "..");
export const workspace = join(root, "../..");

/** The platform packages under packages/format-native, one per published triple. */
export const TRIPLES = [
  "linux-x64-gnu",
  "linux-arm64-gnu",
  "darwin-arm64",
  "darwin-x64",
  "win32-x64-msvc",
] as const;

export function nodeTriple(): string {
  const { platform, arch } = process;
  if (platform === "darwin") {
    return `darwin-${arch}`;
  }
  if (platform === "win32") {
    return `win32-${arch}-msvc`;
  }
  const report = process.report.getReport() as { header?: { glibcVersionRuntime?: string } };
  return `${platform}-${arch}-${report.header?.glibcVersionRuntime ? "gnu" : "musl"}`;
}

/** `libtorso_format_ffi.so` / `.dylib`, or `torso_format_ffi.dll`, as cargo names the cdylib. */
export function libraryFile(platform: NodeJS.Platform = process.platform): string {
  if (platform === "win32") {
    return "torso_format_ffi.dll";
  }
  return `libtorso_format_ffi.${platform === "darwin" ? "dylib" : "so"}`;
}

/** The host cdylib that `cargo build -p torso-format-ffi --release` writes. */
export const hostLibrary = join(workspace, "target/release", libraryFile());

/** Where the platform package for `triple` lives in the workspace. */
export function platformPackage(triple: string): string {
  return join(root, "../format-native", triple);
}

/**
 * Builds the FFI crate for the host, with the data pack compiled in (`embedded-data`: a server
 * has no app bundle to share it from; React Native's builds leave it out and map
 * `@torso/intl-data`'s).
 */
export const cargoBuild = [
  "build",
  "-p",
  "torso-format-ffi",
  "--release",
  "--locked",
  "--features",
  "embedded-data",
];
