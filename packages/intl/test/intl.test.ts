import { describe, expect, it, vi } from "vitest";

import {
  IntlError,
  createIntl,
  defineMessages,
  direction,
  fallbackChain,
  formatMessage,
  negotiate,
  type CatalogueData,
  type Manifest,
  type MessageError,
} from "../src/index.ts";

const en: CatalogueData = {
  v: 1,
  locale: "en",
  ns: "common",
  messages: {
    hello: "Hello {$name}!",
    items: ".input {$n :integer}\n.match $n\n0 {{No items}}\none {{{$n} item}}\n* {{{$n} items}}",
    terms: "Read the {#link}terms{/link}.",
    onlyEn: "English only",
  },
};
const fr: CatalogueData = {
  v: 1,
  locale: "fr",
  ns: "common",
  messages: {
    hello: "Bonjour {$name} !",
    items:
      ".input {$n :integer}\n.match $n\n0 {{Aucun article}}\none {{{$n} article}}\n* {{{$n} articles}}",
  },
};
const ar: CatalogueData = {
  v: 1,
  locale: "ar",
  ns: "common",
  messages: { hello: "مرحبا {$name}" },
};

const manifest: Manifest = {
  v: 1,
  source: "en",
  locales: {
    en: { dir: "ltr", namespaces: { common: async () => ({ default: en }) } },
    fr: { dir: "ltr", namespaces: { common: async () => ({ default: fr }) } },
    ar: { dir: "rtl", namespaces: { common: async () => ar } },
  },
};

describe("createIntl", () => {
  it("negotiates, loads lazily and falls back to the source locale", async () => {
    const intl = await createIntl({ manifest, locales: ["fr-CA", "en"], bidi: false });
    expect(intl.locale).toBe("fr");
    expect(intl.locales).toEqual(["fr", "en"]);
    expect(intl.dir).toBe("ltr");
    expect(intl.t("hello", { name: "Zoé" })).toBe("Bonjour Zoé !");
    expect(intl.t("items", { n: 1500 })).toBe("1 500 articles");
    const fallback = intl.format("onlyEn");
    expect(fallback.text).toBe("English only");
    expect(fallback.locale).toBe("en");
  });

  it("isolates placeholders by default and knows RTL", async () => {
    const intl = await createIntl({ manifest, locales: "ar-EG" });
    expect(intl.locale).toBe("ar");
    expect(intl.dir).toBe("rtl");
    expect(intl.t("hello", { name: "Sam" })).toBe("مرحبا ⁨Sam⁩");
  });

  it("reports missing messages and bad arguments without throwing", async () => {
    const onError = vi.fn<(e: MessageError) => void>();
    const intl = await createIntl({ manifest, locales: "en", onError, bidi: false });
    expect(intl.t("nope")).toBe("{nope}");
    expect(intl.t("hello")).toBe("Hello {$name}!");
    expect(onError.mock.calls.map(([e]) => e.code)).toEqual([
      "missing-message",
      "unresolved-variable",
    ]);
  });

  it("throws in strict mode", async () => {
    const intl = await createIntl({ manifest, strict: true });
    expect(() => intl.t("nope")).toThrow(IntlError);
  });

  it("returns parts for markup, never HTML", async () => {
    const intl = await createIntl({ manifest });
    const { parts } = intl.format("terms");
    expect(parts.map((p) => [p.type, p.kind ?? p.value])).toEqual([
      ["text", "Read the "],
      ["markup", "open"],
      ["text", "terms"],
      ["markup", "close"],
      ["text", "."],
    ]);
  });

  it("switches locale without touching the original", async () => {
    const intl = await createIntl({ manifest, locales: "en", bidi: false });
    const french = await intl.withLocale("fr");
    expect(french.t("items", { n: 0 })).toBe("Aucun article");
    expect(intl.t("items", { n: 0 })).toBe("No items");
  });

  it("switches locale with catalogues and no manifest", async () => {
    const intl = await createIntl({ catalogues: [en, fr], locales: "en", bidi: false });
    const french = await intl.withLocale("fr");
    expect(french.locale).toBe("fr");
    expect(french.t("items", { n: 0 })).toBe("Aucun article");
    expect(intl.t("items", { n: 0 })).toBe("No items");
  });

  it("keeps namespaces the source locale lacks when switching", async () => {
    const extra: Manifest = {
      ...manifest,
      locales: {
        ...manifest.locales,
        fr: {
          dir: "ltr",
          namespaces: {
            ...manifest.locales["fr"]!.namespaces,
            shop: async () => ({ v: 1, locale: "fr", ns: "shop", messages: { buy: "Acheter" } }),
          },
        },
      },
    };
    const intl = await createIntl({ manifest: extra, locales: "en" });
    await intl.load("shop"); // English has no `shop` catalogue: nothing loads.
    const french = await intl.withLocale("fr");
    expect(french.t("buy")).toBe("Acheter");
  });

  it("takes catalogues without a manifest, and treats IDs as plain strings", async () => {
    const intl = await createIntl({
      catalogues: [{ v: 1, locale: "en", messages: { __proto__: "proto", constructor: "c" } }],
    });
    expect(intl.t("constructor")).toBe("c");
    expect(intl.t("toString")).toBe("{toString}");
  });

  it("rejects malformed catalogues", async () => {
    const intl = await createIntl({ manifest });
    expect(() => intl.add({ v: 2, locale: "en", messages: {} } as never)).toThrow(IntlError);
    expect(() => intl.add({ v: 1, locale: "en", messages: { "": "x" } })).toThrow(
      /valid message ID/,
    );
  });
});

describe("helpers", () => {
  it("negotiates with CLDR fallback and scripts", () => {
    expect(negotiate(["pt-AO"], ["pt-PT", "pt-BR"])).toBe("pt-PT");
    expect(negotiate(["zh-TW"], ["zh-CN"])).toBeUndefined();
    expect(fallbackChain("en-AU")).toEqual(["en-AU", "en-001", "en"]);
    expect(direction("he")).toBe("rtl");
    expect(direction("en")).toBe("ltr");
  });

  it("formats one-off messages and reports syntax errors with a code", () => {
    expect(formatMessage("{$n :number}", "de", { n: 1234.5 }).text).toBe("1.234,5");
    expect(formatMessage("{$big :number}", "en", { big: 12345678901234567890n }).text).toBe(
      "12,345,678,901,234,567,890",
    );
    expect(() => formatMessage("{oops", "en")).toThrow(
      expect.objectContaining({ code: "syntax-error" }),
    );
  });

  it("defineMessages returns the IDs", () => {
    const m = defineMessages({ "cart.title": { message: "Basket", description: "Heading" } });
    expect(m["cart.title"]).toBe("cart.title");
  });
});
