import { statSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { packFile, packUrl } from "../src/index.ts";

const crate = new URL("../../../crates/torso-format/data/torso-format.postcard", import.meta.url);

describe("web and Node", () => {
  it("points at the pack, the same file the crate builds with", () => {
    const url = packUrl();
    expect(url.protocol).toBe("file:");
    expect(url.pathname.endsWith("/assets/torso-intl-data/torso-format.postcard")).toBe(true);
    expect(statSync(fileURLToPath(url)).size).toBe(statSync(crate).size);
  });

  it("is what the package exports as ./torso-format.postcard", () => {
    expect(import.meta.resolve("@torso/intl-data/torso-format.postcard")).toBe(packUrl().href);
  });

  it("has no device file", () => {
    expect(packFile()).toBeUndefined();
  });
});
