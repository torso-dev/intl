import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { USAGE, run } from "../../src/cli/main.ts";
import { fixture } from "./helpers.ts";

const capture = () => {
  const out: string[] = [];
  const err: string[] = [];
  return { out, err, io: { out: (s: string) => out.push(s), err: (s: string) => err.push(s) } };
};

describe("torso-intl", () => {
  it("prints usage, and exits 2 on an unknown command or option", async () => {
    const c = capture();
    expect(await run(["--help"], c.io)).toBe(0);
    expect(c.out.join("")).toBe(USAGE);
    expect(await run(["frobnicate"], c.io)).toBe(2);
    expect(c.err.at(-1)).toMatch(/^Unknown command "frobnicate"/);
    expect(await run(["check", "--bogus"], c.io)).toBe(2);
    expect(await run(["--version"], c.io)).toBe(0);
    expect(c.out.at(-1)).toMatch(/^\d+\.\d+\.\d+\n$/);
  });

  it("runs commands against the config it finds", async () => {
    const p = fixture();
    const c = capture();
    expect(await run(["extract", "--check", "--cwd", p.root], c.io)).toBe(1);
    expect(await run(["extract", "--cwd", `${p.root}/src`], c.io)).toBe(0);
    expect(
      await run(
        ["check", "--format", "json", "--config", `${p.root}/torso-intl.config.json`],
        c.io,
      ),
    ).toBe(1);
    expect(JSON.parse(c.out.at(-1)!).errors).toBe(2);
    expect(
      await run(["sync", "export", "--locale", "fr", "--format", "po", "--cwd", p.root], c.io),
    ).toBe(0);
    expect(c.out.at(-1)).toContain('msgctxt "hello"');
    expect(await run(["sync", "frob", "--cwd", p.root], c.io)).toBe(2);
  });

  it("reports a missing or bad config without a stack trace", async () => {
    const c = capture();
    const root = resolve("/"); // `D:\` or similar on Windows.
    expect(await run(["check", "--cwd", root], c.io)).toBe(1);
    expect(c.err.at(-1)).toContain(`torso-intl: No torso-intl.config.json in ${root} or above it`);
    expect(c.err.at(-1)).not.toMatch(/\n\s+at /);
  });

  // Node runs `.ts` files directly from 22.18 (type stripping); older Nodes can't.
  const strips = (process.features as { typescript?: unknown }).typescript !== undefined;
  it.skipIf(!strips)("runs as a script: node src/cli/main.ts --help", () => {
    const main = fileURLToPath(new URL("../../src/cli/main.ts", import.meta.url));
    const r = spawnSync(process.execPath, [main, "--help"], { encoding: "utf8" });
    expect(r.status).toBe(0);
    expect(r.stdout).toBe(USAGE);
    const bad = spawnSync(process.execPath, [main, "nope"], { encoding: "utf8" });
    expect(bad.status).toBe(2);
  });
});
