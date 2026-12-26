import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { describe, expect, it } from "vitest";

const pkg = resolve(import.meta.dirname, "..");
const read = (path: string) => readFileSync(join(pkg, path), "utf8");
const KOTLIN = "android/src/main/java/dev/torso/intldata/TorsoIntlDataModule.kt";

describe("native sources", () => {
  it("names the Turbo Module and its codegen library the same everywhere", () => {
    const { codegenConfig } = JSON.parse(read("package.json"));
    expect(codegenConfig.name).toBe("TorsoIntlDataSpec");
    expect(codegenConfig.jsSrcsDir).toBe("src");
    expect(read("src/NativeTorsoIntlData.ts")).toContain(
      'TurboModuleRegistry.get<Spec>("TorsoIntlData")',
    );

    const objc = read("ios/RCTTorsoIntlData.mm");
    expect(objc).toContain(`#import <${codegenConfig.name}/${codegenConfig.name}.h>`);
    expect(objc).toContain("RCT_EXPORT_MODULE(TorsoIntlData)");
    expect(objc).toContain("NativeTorsoIntlDataSpecJSI");
    expect(codegenConfig.ios.modulesProvider).toEqual({ TorsoIntlData: "RCTTorsoIntlData" });
    expect(read("TorsoIntlData.podspec")).toContain("install_modules_dependencies(s)");

    const gradle = read("android/build.gradle");
    expect(gradle).toContain(`libraryName = "${codegenConfig.name}"`);
    expect(gradle).toContain(`codegenJavaPackageName = "${codegenConfig.android.javaPackageName}"`);
    const kotlin = read(KOTLIN);
    expect(kotlin).toContain(`package ${codegenConfig.android.javaPackageName}`);
    expect(kotlin).toContain("NativeTorsoIntlDataSpec(reactContext)");
  });

  it("ships the one pack file every platform finds", () => {
    const { exports, files } = JSON.parse(read("package.json"));
    const asset = "assets/torso-intl-data/torso-format.postcard";
    expect(exports["./torso-format.postcard"]).toBe(`./${asset}`);
    expect(files).toContain("assets");
    // iOS: the resource bundle the module opens.
    const podspec = read("TorsoIntlData.podspec");
    expect(podspec).toContain(`'TorsoIntlData' => ['${asset}']`);
    const objc = read("ios/RCTTorsoIntlData.mm");
    expect(objc).toContain('URLForResource:@"TorsoIntlData" withExtension:@"bundle"');
    expect(objc).toContain('pathForResource:@"torso-format" ofType:@"postcard"');
    // Android: ../assets is an assets directory, so the asset is the path under it.
    expect(read("android/build.gradle")).toContain('assets.srcDirs += ["../assets"]');
    expect(read(KOTLIN)).toContain('ASSET = "torso-intl-data/torso-format.postcard"');
    // The web entry's URL.
    expect(read("src/index.ts")).toContain(`"../${asset}"`);
  });
});
