// Notations, units, roundingIncrement and ranges on the real wasm engine. Expected strings were
// checked against Node's Intl (CLDR 48) where CLDR 49 agrees; the Rust conformance tests cover
// many more locales.
import { describe, expect, it } from "vitest";

import { NumberFormat, PluralRules, supportedUnits } from "../src/index.web.ts";

const nbsp = String.fromCodePoint(0xa0);

const unit = (u: string, unitDisplay: "short" | "narrow" | "long", v: number, l = "en-US") =>
  new NumberFormat(l, { style: "unit", unit: u, unitDisplay }).format(v);

describe("NumberFormat notations", () => {
  it("formats scientific and engineering notation", () => {
    const sci = new NumberFormat("en-US", { notation: "scientific" });
    expect([1234, 0.00012, -1234, 0, 9.9996].map(sci.format)).toEqual([
      "1.234E3",
      "1.2E-4",
      "-1.234E3",
      "0E0",
      "1E1",
    ]);
    expect(new NumberFormat("ar-EG", { notation: "scientific" }).format(1234)).toBe("١٫٢٣٤أس٣");
    expect(new NumberFormat("en-US", { notation: "engineering" }).format(12345678)).toBe(
      "12.346E6",
    );
    expect(sci.formatToParts(-0.00012)).toEqual([
      { type: "minusSign", value: "-" },
      { type: "integer", value: "1" },
      { type: "decimal", value: "." },
      { type: "fraction", value: "2" },
      { type: "exponentSeparator", value: "E" },
      { type: "exponentMinusSign", value: "-" },
      { type: "exponentInteger", value: "4" },
    ]);
    expect(sci.resolvedOptions().notation).toBe("scientific");
  });

  it("formats compact currency, percent and units", () => {
    const usd = new NumberFormat("en-US", {
      notation: "compact",
      style: "currency",
      currency: "USD",
    });
    expect([1234, 1234567, -1234, 999999].map(usd.format)).toEqual([
      "$1.2K",
      "$1.2M",
      "-$1.2K",
      "$1M",
    ]);
    expect(usd.formatToParts(-1234)).toEqual([
      { type: "minusSign", value: "-" },
      { type: "currency", value: "$" },
      { type: "integer", value: "1" },
      { type: "decimal", value: "." },
      { type: "fraction", value: "2" },
      { type: "compact", value: "K" },
    ]);
    expect(
      new NumberFormat("de-DE", { notation: "compact", style: "currency", currency: "EUR" }).format(
        1234567,
      ),
    ).toBe(`1,2${nbsp}Mio.${nbsp}€`);
    expect(new NumberFormat("en-US", { notation: "compact", style: "percent" }).format(12345)).toBe(
      "1.2M%",
    );
    expect(
      new NumberFormat("en-US", {
        notation: "compact",
        style: "unit",
        unit: "kilometer",
        unitDisplay: "long",
      }).format(1234567),
    ).toBe("1.2M kilometers");
  });
});

describe("NumberFormat units", () => {
  it("supports every sanctioned unit and X-per-Y compounds", () => {
    expect(supportedUnits()).toHaveLength(45);
    expect(supportedUnits()).toContain("mile-scandinavian");
    expect(unit("gigabyte", "short", 1.5)).toBe("1.5 GB");
    expect(unit("celsius", "short", -3)).toBe("-3°C");
    expect(unit("percent", "long", 1)).toBe("1 percent");
    expect(unit("kilometer-per-hour", "long", 1)).toBe("1 kilometer per hour");
    expect(unit("gigabyte-per-second", "long", 5)).toBe("5 gigabytes per second");
    expect(unit("kilometer-per-hour", "long", 2, "ja-JP")).toBe("時速 2 キロメートル");
    expect(unit("kilometer-per-hour", "long", 5, "ru-RU")).toBe("5 километров в час");
    expect(
      () => new NumberFormat("en", { style: "unit", unit: "kilometer-per-lightyear" }),
    ).toThrow(RangeError);
  });
});

describe("NumberFormat roundingIncrement", () => {
  it("rounds to increments and checks ECMA-402's constraints", () => {
    const nickel = new NumberFormat("en-US", {
      roundingIncrement: 5,
      minimumFractionDigits: 2,
      maximumFractionDigits: 2,
    });
    expect(nickel.format(1.237)).toBe("1.25");
    expect(nickel.resolvedOptions().roundingIncrement).toBe(5);
    expect(
      new NumberFormat("en-US", { roundingIncrement: 25, maximumFractionDigits: 0 }).format(1237),
    ).toBe("1,225");
    expect(
      new NumberFormat("en-US", {
        roundingIncrement: 5,
        style: "currency",
        currency: "USD",
      }).format(1.23),
    ).toBe("$1.25");
    expect(() => new NumberFormat("en", { roundingIncrement: 3 })).toThrow(RangeError);
    expect(
      () => new NumberFormat("en", { roundingIncrement: 5, maximumSignificantDigits: 2 }),
    ).toThrow(TypeError);
    expect(
      () => new NumberFormat("en", { roundingIncrement: 5, maximumFractionDigits: 2 }),
    ).toThrow(RangeError);
  });
});

describe("NumberFormat ranges", () => {
  it("formats ranges, collapsing shared affixes", () => {
    expect(new NumberFormat("en-US").formatRange(3, 5)).toBe("3–5");
    expect(new NumberFormat("en-US").formatRange(-5, 3)).toBe("-5 – 3");
    expect(new NumberFormat("ja-JP").formatRange(3, 5)).toBe("3～5");
    const usd = new NumberFormat("en-US", { style: "currency", currency: "USD" });
    expect(usd.formatRange(3, 5)).toBe("$3.00 – $5.00");
    expect(usd.formatRange(-5, -3)).toBe("-$5.00–3.00");
    expect(
      new NumberFormat("en-US", {
        style: "unit",
        unit: "kilometer",
        unitDisplay: "long",
      }).formatRange(1, 5),
    ).toBe("1–5 kilometers");
    expect(
      new NumberFormat("ru-RU", {
        style: "unit",
        unit: "kilometer",
        unitDisplay: "long",
      }).formatRange(-5, 3),
    ).toBe("-5 – 3 километра");
    expect(new NumberFormat("fr-FR", { style: "percent" }).formatRange(0.03, 0.05)).toBe(
      `3–5${nbsp}%`,
    );
  });

  it("marks approximate ranges and takes exact inputs", () => {
    const whole = new NumberFormat("en-US", {
      style: "currency",
      currency: "USD",
      maximumFractionDigits: 0,
    });
    expect(whole.formatRange(2.9, 3.1)).toBe("~$3");
    expect(whole.formatRangeToParts(2.9, 3.1)).toEqual([
      { type: "approximatelySign", value: "~", source: "shared" },
      { type: "currency", value: "$", source: "shared" },
      { type: "integer", value: "3", source: "shared" },
    ]);
    const nf = new NumberFormat("en-US");
    expect(nf.formatRange(5n, 10n)).toBe("5–10");
    expect(nf.formatRange("1e3", 2000)).toBe("1,000–2,000");
    expect(nf.formatRange(12345678901234567890n, 12345678901234567891n)).toBe(
      "12,345,678,901,234,567,890–12,345,678,901,234,567,891",
    );
    expect(nf.formatRange(Infinity, 3)).toBe("∞–3");
  });

  it("gives every part a source", () => {
    expect(
      new NumberFormat("en-US", { style: "unit", unit: "kilometer" }).formatRangeToParts(3, 5),
    ).toEqual([
      { type: "integer", value: "3", source: "startRange" },
      { type: "literal", value: "–", source: "shared" },
      { type: "integer", value: "5", source: "endRange" },
      { type: "literal", value: " ", source: "shared" },
      { type: "unit", value: "km", source: "shared" },
    ]);
  });

  it("throws Intl's errors", () => {
    const nf = new NumberFormat("en-US");
    expect(() => nf.formatRange(NaN, 1)).toThrow(RangeError);
    expect(() => nf.formatRange(1, "abc")).toThrow(RangeError);
    // @ts-expect-error -- formatRange requires both ends.
    expect(() => nf.formatRange(undefined, 1)).toThrow(TypeError);
  });
});

describe("PluralRules.selectRange", () => {
  it("uses CLDR plural ranges", () => {
    expect(new PluralRules("en-US").selectRange(1, 2)).toBe("other");
    const ru = new PluralRules("ru-RU");
    expect([ru.selectRange(1, 2), ru.selectRange(0, 1), ru.selectRange(2, 5)]).toEqual([
      "few",
      "one",
      "many",
    ]);
    expect(new PluralRules("fr-FR").selectRange(0, 1)).toBe("one");
    expect(new PluralRules("en-US", { type: "ordinal" }).selectRange(1, 2)).toBe("other");
    expect(ru.selectRange(1n, 21n)).toBe("one");
    expect(() => ru.selectRange(NaN, 1)).toThrow(RangeError);
    // @ts-expect-error -- selectRange requires both ends.
    expect(() => ru.selectRange(1)).toThrow(TypeError);
  });

  it("accepts roundingIncrement", () => {
    const pr = new PluralRules("en-US", {
      roundingIncrement: 5,
      minimumFractionDigits: 1,
      maximumFractionDigits: 1,
    });
    expect(pr.resolvedOptions().roundingIncrement).toBe(5);
    expect(pr.select(1.02)).toBe("other");
  });
});
