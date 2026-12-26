import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { extract } from "../../src/cli/extract.ts";
import {
  CliError,
  inside,
  loadProject,
  namespaceOf,
  readCatalogue,
  validateConfig,
} from "../../src/cli/project.ts";
import { scanSource } from "../../src/cli/scan.ts";
import { fixture, read, readJson, write } from "./helpers.ts";

describe("scanSource", () => {
  it("finds t(), .t(), .format(), <T id> and defineMessages", () => {
    const r = scanSource(
      [
        'import { defineMessages } from "@torso/intl";',
        "const m = defineMessages({",
        '  "a.one": { message: "One {$n}", description: "First" },',
        "  two: { message: `Two` },",
        "});",
        't("plain");',
        "intl.t(`template`);",
        'x.format("formatted", {});',
        "t(m.two);",
        't(m["a.one"]);',
        "t(dynamic);",
        "t(`with ${x}`);",
        "date.format(d);",
        'const el = <T id="jsx" values={{ n: 1 }} />;',
        "const el2 = <T id={'jsx2'} />;",
        "const el3 = <T id={name} />;",
        'export default defineMessages({ three: { message: "Three" } });',
      ].join("\n"),
      "x.tsx",
    );
    expect(r.references.map((x) => x.id).toSorted()).toEqual(
      ["a.one", "formatted", "jsx", "jsx2", "plain", "template", "two"].toSorted(),
    );
    expect(r.definitions).toEqual([
      { id: "a.one", file: "x.tsx", line: 3, column: 3, message: "One {$n}", description: "First" },
      { id: "two", file: "x.tsx", line: 4, column: 3, message: "Two" },
      { id: "three", file: "x.tsx", line: 17, column: 33, message: "Three" },
    ]);
    // Non-literal IDs are reported with where they are; `.format(d)` isn't (dates use it).
    expect(r.warnings.map((w) => `${w.line}:${w.column} ${w.message}`)).toEqual([
      "11:3 the message ID isn't a string literal, so it can't be extracted",
      "12:3 the message ID isn't a string literal, so it can't be extracted",
      "16:16 <T id> isn't a string literal, so it can't be extracted",
    ]);
  });

  it("warns about defineMessages it can't read", () => {
    const r = scanSource(
      'defineMessages({ a: { message: msg }, ...rest, b: "bare", [k]: { message: "x" } });',
      "y.ts",
    );
    expect(r.definitions).toEqual([]);
    expect(r.warnings.map((w) => w.message)).toEqual([
      `defineMessages: "a"'s message isn't a string literal`,
      "defineMessages: spread properties can't be extracted",
      `defineMessages: "b" must be { message, description? }`,
      "defineMessages: the ID must be an identifier or a string literal",
    ]);
  });
});

describe("config", () => {
  it("fills in defaults and puts the source locale first", () => {
    expect(validateConfig({ sourceLocale: "en", locales: ["fr", "en"] }, "c.json")).toEqual({
      sourceLocale: "en",
      locales: ["en", "fr"],
      catalogues: "locales/{locale}/{ns}.json",
      include: ["src/**/*.{ts,tsx}"],
      exclude: [],
      out: "src/locales.gen",
      defaultNamespace: "common",
      pseudo: false,
    });
  });

  it("lists every problem", () => {
    expect(() =>
      validateConfig(
        {
          sourceLocale: "en-us",
          locales: ["fr", "../x"],
          catalogues: "../locales/{locale}.json",
          out: "/tmp/out",
          defaultNamespace: "a/b",
          pseudo: "yes",
          extra: 1,
        },
        "c.json",
      ),
    ).toThrow(
      [
        "c.json has problems:",
        '  - unknown setting "extra"',
        '  - sourceLocale: write "en-US", not "en-us"',
        `  - locales[1]: "../x" isn't a BCP 47 locale tag`,
        "  - catalogues must contain {locale} and {ns} once each",
        "  - catalogues must be a relative path inside the project",
        "  - out must be a relative path inside the project",
        `  - defaultNamespace: "a/b" isn't a namespace (letters, digits, _ and -)`,
        "  - pseudo must be true or false",
      ].join("\n"),
    );
  });

  it("finds the config from a subdirectory and refuses paths outside the project", () => {
    const p = fixture();
    const sub = loadProject({ cwd: `${p.root}/src` });
    expect(sub.root).toBe(p.root);
    expect(() => inside(p, "../elsewhere.json")).toThrow(CliError);
    expect(() => inside(p, "/etc/passwd")).toThrow(/outside the project/);
    expect(inside(p, "locales/x.json")).toBe(join(p.root, "locales", "x.json"));
  });

  it("maps IDs to namespaces", () => {
    const p = fixture();
    expect(namespaceOf(p, "cart.items")).toBe("cart");
    expect(namespaceOf(p, "hello")).toBe("common");
    expect(namespaceOf(p, ".hidden")).toBe("common");
    expect(namespaceOf(p, "a b.c")).toBeUndefined();
  });
});

describe("extract", () => {
  it("adds new messages, updates changed ones, and keeps everything else in order", () => {
    const p = fixture();
    const before = readJson(p, "locales/en/common.json");
    const r = extract(p);
    expect(r.exitCode).toBe(0);
    expect(r.added).toEqual(["greeting"]);
    expect(r.updated).toEqual(["cart.checkout"]);
    expect(r.changed).toEqual(["locales/en/cart.json", "locales/en/common.json"]);
    expect(r.lines).toContain(
      "src/App.tsx:15:13: warning: the message ID isn't a string literal, so it can't be extracted",
    );

    const common = readJson(p, "locales/en/common.json");
    // Existing keys keep their order, new ones are appended, nothing is deleted.
    expect(Object.keys(common.messages)).toEqual([...Object.keys(before.messages), "greeting"]);
    expect(common.messages.greeting).toEqual({
      message: "Welcome back, {$name}!",
      description: "Shown after sign-in",
    });
    expect(common.messages.legacy).toBe("No longer used");
    const cart = readJson(p, "locales/en/cart.json");
    expect(cart.messages["cart.checkout"]).toEqual({
      message: "Check out",
      description: "The basket's main button",
    });
    expect(read(p, "locales/en/cart.json")).toMatch(/^\{\n {2}"v": 1,\n[\s\S]*\}\n$/);

    // A second run changes nothing.
    expect(extract(p).changed).toEqual([]);
  });

  it("--check writes nothing and exits 1 when catalogues are stale", () => {
    const p = fixture();
    const text = read(p, "locales/en/common.json");
    const r = extract(p, { check: true });
    expect(r.exitCode).toBe(1);
    expect(r.lines.at(-1)).toMatch(/out of date .*run torso-intl extract/);
    expect(read(p, "locales/en/common.json")).toBe(text);
    extract(p);
    expect(extract(p, { check: true }).exitCode).toBe(0);
  });

  it("creates a namespace's catalogue when the code adds one", () => {
    const p = fixture();
    write(
      p,
      "src/account.ts",
      'defineMessages({ "account.title": { message: "Your account" } });\n',
    );
    extract(p);
    expect(readCatalogue(p, "en", "account").messages.get("account.title")).toBe("Your account");
    expect(readJson(p, "locales/en/account.json")).toEqual({
      v: 1,
      locale: "en",
      ns: "account",
      messages: { "account.title": "Your account" },
    });
  });
});
