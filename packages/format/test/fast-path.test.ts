import { afterEach, describe, expect, it } from "vitest";

import { useFastPath } from "../src/core.ts";
import {
  Collator,
  DateTimeFormat,
  DisplayNames,
  ListFormat,
  NumberFormat,
  PluralRules,
  RelativeTimeFormat,
} from "../src/index.web.ts";

afterEach(() => useFastPath(undefined));

describe("a formatter's recent strings", () => {
  it("are the same text as formatting afresh, -0 and NaN included", () => {
    const nf = new NumberFormat("en-US", { maximumFractionDigits: 1 });
    for (const v of [1234.5, 1234.5, -0, 0, -0, Number.NaN, Number.NaN, 1e21]) {
      expect(nf.format(v)).toBe(new NumberFormat("en-US", { maximumFractionDigits: 1 }).format(v));
    }
    expect(nf.format(-0)).toBe("-0");
    expect(nf.format(0)).toBe("0");
  });

  it("stay correct past the limit, when the map starts again", () => {
    const df = new DateTimeFormat("en-GB", { timeStyle: "medium", timeZone: "UTC" });
    const fresh = new DateTimeFormat("en-GB", { timeStyle: "medium", timeZone: "UTC" });
    for (let i = 0; i < 600; i++) {
      expect(df.format(i * 1000)).toBe(
        fresh
          .formatToParts(i * 1000)
          .map((p) => p.value)
          .join(""),
      );
    }
  });
});

describe("the fast path", () => {
  it("is used for numbers and dates, and the binding when it declines", () => {
    const seen: string[] = [];
    useFastPath({
      number: (_n, v) => (seen.push(`n${v}`), v === 1 ? "one" : undefined),
      date: (_n, ms) => (seen.push(`d${ms}`), undefined),
    });
    const nf = new NumberFormat("en-US");
    expect(nf.format(1)).toBe("one");
    expect(nf.format(2)).toBe("2");
    // A decimal string takes the exact path, never the fast one.
    expect(nf.format("3")).toBe("3");
    const df = new DateTimeFormat("en-US", { year: "numeric", timeZone: "UTC" });
    expect(df.format(0)).toBe("1970");
    expect(seen).toEqual(["n1", "n2", "d0"]);
  });

  it("still throws the binding's errors", () => {
    useFastPath({ number: () => undefined, date: () => undefined });
    expect(() => new DateTimeFormat("en-US").format(Number.NaN)).toThrow(RangeError);
  });
});

describe("the fast path for the other calls", () => {
  const declines = {
    number: () => undefined,
    date: () => undefined,
    decimal: () => undefined,
    pluralSelect: () => undefined,
    relativeTime: () => undefined,
    displayName: () => undefined,
    list: () => undefined,
    compare: () => undefined,
  };

  it("gives the binding's answers when it declines", () => {
    const expected = {
      decimal: new NumberFormat("de-DE").format(12345678901234567890n),
      plural: new PluralRules("pl").select(5),
      relative: new RelativeTimeFormat("en", { numeric: "auto" }).format(-1, "day"),
      name: new DisplayNames("en", { type: "region" }).of("DE"),
      none: new DisplayNames("en", { type: "region", fallback: "none" }).of("XZ"),
      list: new ListFormat("en").format(["a", "b", "c"]),
      order: new Collator("de").compare("Äpfel", "apple"),
    };
    useFastPath(declines);
    expect(new NumberFormat("de-DE").format(12345678901234567890n)).toBe(expected.decimal);
    expect(new PluralRules("pl").select(5)).toBe(expected.plural);
    expect(new RelativeTimeFormat("en", { numeric: "auto" }).format(-1, "day")).toBe(
      expected.relative,
    );
    expect(new DisplayNames("en", { type: "region" }).of("DE")).toBe(expected.name);
    expect(new DisplayNames("en", { type: "region", fallback: "none" }).of("XZ")).toBe(
      expected.none,
    );
    expect(new ListFormat("en").format(["a", "b", "c"])).toBe(expected.list);
    expect(new Collator("de").compare("Äpfel", "apple")).toBe(expected.order);
  });

  it("uses its answers, null meaning no name", () => {
    useFastPath({
      ...declines,
      decimal: (_n, v) => `d:${v}`,
      pluralSelect: () => "few",
      relativeTime: (_n, v, unit) => `${v} ${unit}`,
      displayName: (_n, code) => (code === "XZ" ? null : `name of ${code}`),
      list: (_n, items) => items.join("+"),
      compare: () => -1,
    });
    expect(new NumberFormat("en").format(10n)).toBe("d:10");
    expect(new PluralRules("pl").select(5)).toBe("few");
    expect(new RelativeTimeFormat("en").format(-1, "day")).toBe("-1 day");
    expect(new DisplayNames("en", { type: "region" }).of("DE")).toBe("name of DE");
    expect(new DisplayNames("en", { type: "region" }).of("XZ")).toBeUndefined();
    expect(new ListFormat("en").format(["a", "b"])).toBe("a+b");
    expect(new Collator("de").compare("b", "a")).toBe(-1);
    // Identical strings never reach it.
    expect(new Collator("de").compare("a", "a")).toBe(0);
  });
});
