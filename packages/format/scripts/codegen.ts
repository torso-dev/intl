// React Native Codegen for the Turbo Module spec (src/NativeFormat.ts). package.json's
// `codegenConfig.includesGeneratedCode` is true, so neither an app's `pod install` nor its Gradle
// build generates this spec: the library ships it, in `ios/generated` and `android/generated`
// (`codegenConfig.outputDir`). Run this after changing NativeFormat.ts or React Native's version
// (`pnpm bindings` does).
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const require = createRequire(join(root, "package.json"));
const rn = dirname(require.resolve("react-native/package.json"));
const codegen = dirname(require.resolve("@react-native/codegen/package.json", { paths: [rn] }));
const pkg = require("./package.json") as {
  codegenConfig: { name: string; jsSrcsDir: string; android: { javaPackageName: string } };
};
const { name, jsSrcsDir, android } = pkg.codegenConfig;
const run = (args: string[]) =>
  execFileSync(process.execPath, args, { cwd: root, stdio: "inherit" });

// iOS: the library flavour of what `pod install` runs for an app. Writes ios/generated/ReactCodegen,
// which Format.podspec compiles (`ios/generated/**`).
rmSync(join(root, "ios/generated"), { recursive: true, force: true });
run([
  join(rn, "scripts/generate-codegen-artifacts.js"),
  "--path",
  ".",
  "--targetPlatform",
  "ios",
  "--source",
  "library",
]);

// Android: the two steps the React Native Gradle plugin runs for a library (GenerateCodegenSchemaTask,
// GenerateCodegenArtifactsTask), so the Java spec lands in `javaPackageName` beside FormatModule.kt
// rather than in com.facebook.fbreact.specs. react-native.config.js points autolinking at the JNI half.
const tmp = mkdtempSync(join(tmpdir(), "torso-format-codegen-"));
try {
  const schema = join(tmp, "schema.json");
  run([
    join(codegen, "lib/cli/combine/combine-js-to-schema-cli.js"),
    "--platform",
    "android",
    schema,
    jsSrcsDir,
  ]);
  rmSync(join(root, "android/generated"), { recursive: true, force: true });
  run([
    join(rn, "scripts/generate-specs-cli.js"),
    "--platform",
    "android",
    "--schemaPath",
    schema,
    "--outputDir",
    "android/generated",
    "--libraryName",
    name,
    "--javaPackageName",
    android.javaPackageName,
  ]);
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
