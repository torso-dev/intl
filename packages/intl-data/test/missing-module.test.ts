import { describe, expect, it, vi } from "vitest";

vi.mock("react-native", () => ({ TurboModuleRegistry: { get: () => null } }));

describe("an app built without the native module", () => {
  it("says which package to add", async () => {
    const { packFile } = await import("../src/index.native.ts");
    expect(() => packFile()).toThrow(
      /TorsoIntlData\) isn't in the app\. Add @torso\/intl-data to the app's own dependencies, run pod install and rebuild/,
    );
  });
});
