// The bundle-size budget in docs/intl/design.md, checked against the build (`pnpm build` runs
// before the tests in CI). Skipped when there's no build.
import { existsSync, readFileSync } from "node:fs";
import { gzipSync } from "node:zlib";

import { describe, expect, it } from "vitest";

const dist = new URL("../dist/", import.meta.url);
const gz = (files: string[]) =>
  gzipSync(files.map((f) => readFileSync(new URL(f, dist), "utf8")).join("\n"), { level: 9 })
    .length;

describe.skipIf(!existsSync(new URL("index.js", dist)))("bundle size", () => {
  it("keeps the runtime within 4 KB gzipped", () => {
    expect(gz(["index.js", "intl.js", "engine.js", "errors.js"])).toBeLessThanOrEqual(4096);
  });

  it("keeps the React bindings within 2 KB gzipped", () => {
    expect(gz(["react.js", "platform.js"])).toBeLessThanOrEqual(2048);
  });
});
