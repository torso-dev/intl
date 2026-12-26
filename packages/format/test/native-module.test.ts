import { describe, expect, it, vi } from "vitest";

vi.mock("react-native", () => ({ TurboModuleRegistry: { get: () => null } }));

describe("an app built without Format's native module", () => {
  it("fails as it loads, saying which packages to add", async () => {
    await expect(import("../src/NativeFormat.ts")).rejects.toThrow(
      /\(Format\) isn't in the app\. Add @torso\/format and @torso\/intl-data to the app's own dependencies, run pod install and rebuild/,
    );
  });
});
