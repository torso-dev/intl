import { afterEach, describe, expect, it } from "vitest";

import { Collator, DisplayNames, Segmenter, setDefaultLocale } from "../src/index.web.ts";
import { install, uninstall } from "../src/intl.web.ts";

// The host's own Intl (Node's ICU), for cross-checks where CLDR 48 and 49 agree.
const Host = {
  Collator: Intl.Collator,
  DisplayNames: Intl.DisplayNames,
  Segmenter: Intl.Segmenter,
  localeCompare: String.prototype.localeCompare,
};

const of = (locale: string, type: Intl.DisplayNamesType, code: string, style?: "short") =>
  new DisplayNames(locale, { type, style }).of(code);

describe("DisplayNames", () => {
  it("names languages, regions, scripts, currencies, calendars and fields", () => {
    expect(of("en", "language", "en-GB")).toBe("British English");
    expect(of("en", "language", "zh-Hant-TW")).toBe("Chinese (Traditional, Taiwan)");
    expect(of("en", "language", "en-GB", "short")).toBe("UK English");
    expect(of("zh", "language", "en-Latn-GB")).toBe("英语（拉丁文，英国）");
    expect(of("en", "region", "419")).toBe("Latin America");
    expect(of("en", "region", "GB", "short")).toBe("UK");
    expect(of("en", "script", "Latn")).toBe("Latin");
    expect(of("fr", "currency", "USD")).toBe("dollar des États-Unis");
    expect(of("en", "calendar", "gregory")).toBe("Gregorian Calendar");
    expect(of("de", "calendar", "japanese")).toBe("Japanischer Kalender");
    expect(of("en", "dateTimeField", "weekOfYear")).toBe("week");
    expect(of("en", "dateTimeField", "weekOfYear", "short")).toBe("wk.");
  });

  it("matches the host's Intl.DisplayNames", () => {
    const cases: [string, Intl.DisplayNamesOptions, string[]][] = [
      ["en", { type: "language" }, ["fr", "fr-CA", "de-AT", "sr-Latn-RS", "en-Latn-US", "xx-US"]],
      ["de", { type: "language", languageDisplay: "standard" }, ["en-GB", "pt-BR"]],
      ["en", { type: "region" }, ["US", "JP", "DE", "001", "ZZ", "XY"]],
      ["ja", { type: "region" }, ["US", "FR"]],
      ["en", { type: "script" }, ["Cyrl", "Arab", "Hans"]],
      ["en", { type: "currency" }, ["EUR", "JPY", "XYZ"]],
      ["fr", { type: "calendar" }, ["gregory", "buddhist", "hebrew"]],
      ["es", { type: "dateTimeField" }, ["year", "month", "day", "hour"]],
      ["en", { type: "region", fallback: "none" }, ["XY"]],
    ];
    for (const [locale, options, codes] of cases) {
      const ours = new DisplayNames(locale, options);
      const host = new Host.DisplayNames(locale, options);
      const got = codes.map((code) => [code, ours.of(code)]);
      expect({ locale, got }).toEqual({ locale, got: codes.map((code) => [code, host.of(code)]) });
      expect(ours.resolvedOptions()).toEqual(host.resolvedOptions());
    }
  });

  it("validates codes and options like Intl", () => {
    const language = new DisplayNames("en", { type: "language" });
    for (const code of ["en_US", "root", "Latn", "en-u-ca-gregory", ""]) {
      expect(() => language.of(code)).toThrow(RangeError);
    }
    expect(() => new DisplayNames("en", { type: "calendar" }).of("gregorian")).toThrow(RangeError);
    expect(() => new DisplayNames("en", { type: "dateTimeField" }).of("week")).toThrow(RangeError);
    // `type` is required, and so is the options object.
    expect(() => new DisplayNames("en", {} as Intl.DisplayNamesOptions)).toThrow(TypeError);
    expect(() => new DisplayNames("en", undefined as unknown as Intl.DisplayNamesOptions)).toThrow(
      TypeError,
    );
    expect(() => new DisplayNames("en", { type: "foo" as "region" })).toThrow(RangeError);
    expect(() => language.of(Symbol("x") as unknown as string)).toThrow(TypeError);
    // Options are read in the spec's order.
    const read: string[] = [];
    const spy = new Proxy(
      { type: "region" },
      {
        get(t, k) {
          read.push(String(k));
          return Reflect.get(t, k);
        },
      },
    );
    expect(new DisplayNames("en", spy as Intl.DisplayNamesOptions)).toBeInstanceOf(DisplayNames);
    expect(read).toEqual(["localeMatcher", "style", "type", "fallback", "languageDisplay"]);
  });
});

describe("Collator", () => {
  const WORDS = "a A b B ä Ä z Z ö o 10 9 2 _a -b é e E ß ss aa Å Ø ø".split(" ");

  it("sorts like the host's Intl.Collator", () => {
    const cases: [string, Intl.CollatorOptions][] = [
      ["en", {}],
      ["de", {}],
      ["sv", {}],
      ["da", {}],
      ["fi", {}],
      ["de-u-co-phonebk", {}],
      ["es-u-co-trad", {}],
      ["en", { sensitivity: "base" }],
      ["en", { sensitivity: "accent" }],
      ["en", { sensitivity: "case" }],
      ["en", { ignorePunctuation: true }],
      ["en", { numeric: true }],
      ["en", { caseFirst: "upper" }],
      ["en-u-kn", {}],
      ["en", { usage: "search", sensitivity: "base" }],
    ];
    for (const [locale, options] of cases) {
      const ours = WORDS.toSorted(new Collator(locale, options).compare);
      const host = WORDS.toSorted(new Host.Collator(locale, options).compare);
      expect({ locale, options, order: ours }).toEqual({ locale, options, order: host });
    }
  });

  it("resolves options like Intl", () => {
    for (const [locale, options] of [
      ["en", {}],
      ["da", {}],
      ["th", {}],
      ["de-u-co-phonebk", {}],
      ["en-u-co-phonebk", {}],
      ["en-u-co-emoji", {}],
      ["de", { usage: "search" }],
      ["en-u-kn", {}],
      ["fr-CA", { sensitivity: "base", ignorePunctuation: true }],
    ] as [string, Intl.CollatorOptions][]) {
      expect(new Collator(locale, options).resolvedOptions()).toEqual(
        new Host.Collator(locale, options).resolvedOptions(),
      );
    }
  });

  it("has a bound compare getter", () => {
    const c = new Collator("en");
    const { compare } = c;
    expect(compare).toBe(c.compare);
    expect(compare.length).toBe(2);
    expect(compare.name).toBe("");
    expect(compare("a", "b")).toBe(-1);
    expect(compare("b", "a")).toBe(1);
    expect(compare("a", "a")).toBe(0);
    // ToString on both arguments.
    expect(compare(undefined as unknown as string, "undefined")).toBe(0);
    expect(() => new Collator("en", null as unknown as Intl.CollatorOptions)).toThrow(TypeError);
    expect(() => new Collator("en", { sensitivity: "x" as "base" })).toThrow(RangeError);
    expect(Object.prototype.toString.call(c)).toBe("[object Intl.Collator]");
  });
});

describe("Segmenter", () => {
  const text = "Hello, world! It's 3.14 o'clock. 👨‍👩‍👧 é 🇫🇷 ภาษาไทยง่ายนิดเดียว 我爱北京天安门";

  it("segments like the host's Intl.Segmenter", () => {
    for (const granularity of ["grapheme", "word", "sentence"] as const) {
      for (const locale of ["en", "th", "zh"]) {
        const ours = [...new Segmenter(locale, { granularity }).segment(text)];
        const host = [...new Host.Segmenter(locale, { granularity }).segment(text)];
        expect({ locale, granularity, ours }).toEqual({ locale, granularity, ours: host });
      }
    }
  });

  it("finds the segment containing an index", () => {
    const words = new Segmenter("en", { granularity: "word" }).segment("Hello, world");
    expect(words.containing(8)).toEqual({
      segment: "world",
      index: 7,
      input: "Hello, world",
      isWordLike: true,
    });
    expect(words.containing(5)).toEqual({
      segment: ",",
      index: 5,
      input: "Hello, world",
      isWordLike: false,
    });
    expect(words.containing()).toEqual(words.containing(0));
    expect(words.containing(-1)).toBeUndefined();
    expect(words.containing(12)).toBeUndefined();
    expect(words.containing(Infinity)).toBeUndefined();
    expect(words.containing(1.9)?.segment).toBe("Hello");
    // UTF-16 indices: the emoji is two code units.
    const graphemes = new Segmenter("en").segment("a👍b");
    expect(graphemes.containing(2)).toEqual({ segment: "👍", index: 1, input: "a👍b" });
    expect([...new Segmenter("en").segment("")]).toEqual([]);
  });

  it("iterates like Intl", () => {
    const segments = new Segmenter("en", { granularity: "sentence" }).segment("One. Two.");
    const iter = segments[Symbol.iterator]();
    expect(Object.prototype.toString.call(iter)).toBe("[object Segmenter String Iterator]");
    // The iterator is itself iterable, through %IteratorPrototype%.
    expect(iter[Symbol.iterator]()).toBe(iter);
    expect(iter.next()).toEqual({
      value: { segment: "One. ", index: 0, input: "One. Two." },
      done: false,
    });
    expect(iter.next().value?.segment).toBe("Two.");
    expect(iter.next()).toEqual({ value: undefined, done: true });
    // Each iteration starts over.
    expect([...segments].map((s) => s.segment)).toEqual(["One. ", "Two."]);
    expect(new Segmenter("fr-CA", { granularity: "word" }).resolvedOptions()).toEqual({
      locale: "fr-CA",
      granularity: "word",
    });
    expect(() => new Segmenter("en", { granularity: "line" as "word" })).toThrow(RangeError);
    expect(() => new Segmenter("en", "word" as unknown as Intl.SegmenterOptions)).toThrow(
      TypeError,
    );
  });
});

describe("install()", () => {
  afterEach(() => {
    uninstall();
    setDefaultLocale("en-US");
  });

  it("routes Intl.DisplayNames, Intl.Collator, Intl.Segmenter and localeCompare", () => {
    install();
    expect(new Intl.Collator("sv")).toBeInstanceOf(Collator);
    expect(new Intl.DisplayNames("en", { type: "region" })).toBeInstanceOf(DisplayNames);
    expect(new Intl.Segmenter("en")).toBeInstanceOf(Segmenter);
    // Collator may be called without `new`; DisplayNames and Segmenter may not.
    expect((Intl.Collator as unknown as (l: string) => Intl.Collator)("en")).toBeInstanceOf(
      Collator,
    );
    expect(() => (Intl.Segmenter as unknown as () => unknown)()).toThrow(TypeError);
    expect("ä".localeCompare("z", "sv")).toBe(1);
    expect("ä".localeCompare("z", "de")).toBe(-1);
    expect("a".localeCompare("B")).toBe(-1);
    expect("10".localeCompare("9", "en", { numeric: true })).toBe(1);
    expect(["b", "a", "C"].toSorted((x, y) => x.localeCompare(y))).toEqual(["a", "b", "C"]);
    expect(() => String.prototype.localeCompare.call(null, "a")).toThrow(TypeError);
    uninstall();
    expect(Intl.Collator).toBe(Host.Collator);
    expect(Intl.Segmenter).toBe(Host.Segmenter);
    expect(String.prototype.localeCompare).toBe(Host.localeCompare);
  });

  it("follows the default locale in localeCompare", () => {
    install();
    expect("ä".localeCompare("z")).toBe(-1);
    setDefaultLocale("sv");
    expect("ä".localeCompare("z")).toBe(1);
  });
});
