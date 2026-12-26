import { describe, expect, it } from "vitest";

import { init, isReady } from "../src/index.web.ts";

describe("init() in Node", () => {
  it("reads file: URLs for the data pack (Node's fetch can't)", async () => {
    // setup.ts already loaded the engine; a second init() is a no-op that resolves.
    await init({
      pack: new URL("../../../crates/torso-format/data/torso-format.postcard", import.meta.url),
    });
    expect(isReady()).toBe(true);
  });
});
