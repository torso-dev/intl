import { describe, expect, it } from "vitest";

import { createPackFile, toPackFile } from "../src/pack-file.ts";

describe("packFile (React Native)", () => {
  it("asks the native module once", () => {
    let calls = 0;
    const packFile = createPackFile(() => ({
      getPackFile: () => {
        calls += 1;
        return { path: "/data/app/base.apk", offset: 4097, length: 19354024 };
      },
    }));
    expect(packFile()).toEqual({ path: "/data/app/base.apk", offset: 4097, length: 19354024 });
    expect(packFile()).toBe(packFile());
    expect(calls).toBe(1);
  });

  it("rejects what a broken module returns", () => {
    for (const bad of [
      undefined,
      {},
      { path: "relative/pack", offset: 0, length: 1 },
      { path: "/pack", offset: -1, length: 1 },
      { path: "/pack", offset: 0.5, length: 1 },
      { path: "/pack", offset: 0, length: 0 },
      { path: "/pack", offset: 0, length: "19354024" },
    ]) {
      expect(() => toPackFile(bad)).toThrow(/Torso Intl Data/);
    }
  });

  it("retries after a failure rather than caching it", () => {
    let fail = true;
    const packFile = createPackFile(() => ({
      getPackFile: () => {
        if (fail) {
          throw new Error("not in the app");
        }
        return { path: "/pack", offset: 0, length: 1 };
      },
    }));
    expect(() => packFile()).toThrow("not in the app");
    fail = false;
    expect(packFile().path).toBe("/pack");
  });
});
