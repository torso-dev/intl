import { describe, expect, it } from "vitest";

import { check, type Diagnostic } from "../../src/cli/check.ts";
import { fixture, write } from "./helpers.ts";

const brief = (ds: readonly Diagnostic[], code: string) =>
  ds.filter((d) => d.code === code).map((d) => `${d.severity} ${d.path}:${d.id}`);

describe("check", () => {
  it("finds each kind of problem", () => {
    const p = fixture();
    const r = check(p);
    const d = r.diagnostics;
    expect(r.exitCode).toBe(1);
    expect(brief(d, "syntax-error")).toEqual(["error locales/pl/cart.json:cart.total"]);
    expect(brief(d, "unknown-argument")).toEqual(["error locales/fr/cart.json:cart.total"]);
    // Defined in code but not extracted yet.
    expect(brief(d, "missing-source")).toEqual(["error locales/en/common.json:greeting"]);
    expect(brief(d, "unused")).toEqual(["warning locales/en/common.json:legacy"]);
    expect(brief(d, "invalid-plural-category")).toEqual([
      "warning locales/en/cart.json:cart.saved",
    ]);
    expect(brief(d, "missing-plural-category")).toEqual([
      "warning locales/fr/common.json:files",
      "warning locales/pl/cart.json:cart.items",
    ]);
    // One marked needs-review, one translated from an older source message.
    expect(brief(d, "needs-review")).toEqual([
      "warning locales/fr/cart.json:cart.checkout",
      "warning locales/ar/common.json:hello",
    ]);
    expect(d.find((x) => x.id === "cart.checkout" && x.code === "needs-review")?.message).toMatch(
      /stale/,
    );
    expect(brief(d, "missing")).toContain("warning locales/pl/common.json:hello");
    expect(brief(d, "missing")).toContain("warning locales/fr/cart.json:cart.saved");
    expect(brief(d, "missing")).not.toContain("warning locales/fr/common.json:hello");

    expect(d.find((x) => x.code === "missing-plural-category" && x.locale === "pl")?.message).toBe(
      "$count has no `few`, `many` variant, which pl needs (cardinal: one, few, many, other)",
    );
    expect(r.lines).toContain(
      "  locales/fr/cart.json:cart.total: unknown-argument: uses $currency, which the source message doesn't have",
    );
    expect(r.lines[0]).toBe("Errors:");
    expect(r.lines.at(-1)).toMatch(/^3 errors, \d+ warnings\.$/);
  });

  it("passes on warnings unless --strict, and prints JSON with --format json", () => {
    const p = fixture();
    write(
      p,
      "locales/pl/cart.json",
      JSON.stringify({ v: 1, locale: "pl", ns: "cart", messages: {} }),
    );
    write(
      p,
      "locales/fr/cart.json",
      JSON.stringify({ v: 1, locale: "fr", ns: "cart", messages: {} }),
    );
    write(p, "src/messages.ts", "export {};\n");
    expect(check(p).exitCode).toBe(0);
    expect(check(p, { strict: true }).exitCode).toBe(1);
    const json = JSON.parse(check(p, { format: "json" }).lines.join("\n"));
    expect(json.errors).toBe(0);
    expect(json.warnings).toBeGreaterThan(0);
    expect(json.diagnostics[0]).toHaveProperty("severity");
  });

  it("doesn't report unused IDs when the code uses none", () => {
    const p = fixture();
    write(p, "src/App.tsx", "export {};\n");
    write(p, "src/messages.ts", "export {};\n");
    expect(check(p).diagnostics.filter((d) => d.code === "unused")).toEqual([]);
  });

  it("reports a malformed catalogue instead of stopping", () => {
    const p = fixture();
    write(p, "locales/ar/common.json", "{ nope");
    const d = check(p).diagnostics.filter((x) => x.code === "catalogue");
    expect(d.map((x) => x.path)).toEqual(["locales/ar/common.json"]);
  });
});
