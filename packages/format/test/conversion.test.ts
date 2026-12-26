// How `format()` and friends read their arguments, compared with ECMA-402. Found by the web demo's
// playground: values that aren't numbers, bigints or decimal literals threw a RangeError, and
// `format("0")` on a DateTimeFormat threw a TypeError, where Intl converts them.
import { describe, expect, it } from "vitest";

import { DateTimeFormat, NumberFormat, PluralRules } from "../src/index.web.ts";

describe("NumberFormat value conversion (ToIntlMathematicalValue)", () => {
  const nf = new NumberFormat("en-US");

  it("passes non-decimal strings through Number", () => {
    expect(nf.format("Infinity")).toBe("∞");
    expect(nf.format("-Infinity")).toBe("-∞");
    expect(nf.format("0x10")).toBe("16");
    expect(nf.format("")).toBe("0");
    expect(nf.format("  ")).toBe("0");
    expect(nf.format("abc")).toBe("NaN");
  });

  it("keeps decimal literals exact", () => {
    expect(nf.format(" 12345678901234567890.5 ")).toBe("12,345,678,901,234,567,890.5");
    expect(nf.format("1e3")).toBe("1,000");
    expect(nf.format("-0")).toBe("-0");
  });

  it("converts other values like Number()", () => {
    const loose = nf.format as (v: unknown) => string;
    expect(loose(undefined)).toBe("NaN");
    expect(loose(null)).toBe("0");
    expect(loose(true)).toBe("1");
    expect(loose(Object(5n))).toBe("5");
    expect(nf.formatToParts("Infinity" as string)).toEqual([{ type: "infinity", value: "∞" }]);
  });

  it("batches mixed values, including ones the exact path can't take", () => {
    expect(nf.formatMany(["1.5", 2n, Number.NaN, -0])).toEqual(["1.5", "2", "NaN", "-0"]);
    expect(nf.formatMany(["1.5", -0])).toEqual(["1.5", "-0"]);
  });

  it("selects plurals for any value", () => {
    expect(new PluralRules("en").select("abc" as string)).toBe("other");
    expect(new PluralRules("en").select("1")).toBe("one");
  });
});

const grouping = (v: unknown) =>
  new NumberFormat("en", { useGrouping: v as boolean }).resolvedOptions().useGrouping;

describe("NumberFormat useGrouping (GetBooleanOrStringNumberFormatOption)", () => {
  it("treats the strings 'true' and 'false' as the default", () => {
    expect(grouping("true")).toBe("auto");
    expect(grouping("false")).toBe("auto");
    expect(
      new NumberFormat("en", { notation: "compact", useGrouping: "true" }).resolvedOptions()
        .useGrouping,
    ).toBe("min2");
  });

  it("reads true as always and any falsy value as false", () => {
    expect(grouping(true)).toBe("always");
    expect(grouping(false)).toBe(false);
    expect(grouping(0)).toBe(false);
    expect(grouping("")).toBe(false);
    expect(new NumberFormat("en", { useGrouping: "true" }).format(1234)).toBe("1,234");
  });
});

describe("DateTimeFormat date conversion (ToNumber, TimeClip)", () => {
  const f = new DateTimeFormat("en-US", { dateStyle: "short", timeZone: "UTC" });
  const loose = f.format as (v: unknown) => string;

  it("converts non-Date values like Number()", () => {
    expect(loose("0")).toBe("1/1/70");
    expect(loose(null)).toBe("1/1/70");
    expect(f.formatToParts(new Date(0))[0]).toEqual({ type: "month", value: "1" });
  });

  it("throws Intl's errors", () => {
    expect(() => loose(1n)).toThrow(TypeError);
    expect(() => loose("not a date")).toThrow(RangeError);
    expect(() => f.format(8.64e15 + 1)).toThrow(RangeError);
    expect(f.format(0.9)).toBe("1/1/70");
  });
});
