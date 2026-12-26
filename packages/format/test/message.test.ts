import { describe, expect, it } from "vitest";

import { MessageFormat, setDefaultTimeZone } from "../src/index.web.ts";

// Outputs cross-checked against intl-messageformat 12.2 on Node 22 (TZ=UTC); differences noted.
const f = (m: string, v: unknown, l = "en") => new MessageFormat(m, l).format({ v: v as number });

describe("MessageFormat", () => {
  const items = "{n, plural, =0 {no items} one {# item} other {# items}}";

  it("formats plurals, selects and arguments", () => {
    const m = new MessageFormat(items, "en");
    expect(m.format({ n: 0 })).toBe("no items");
    expect(m.format({ n: 1 })).toBe("1 item");
    expect(m.format({ n: 1234.5 })).toBe("1,234.5 items");
    expect(new MessageFormat(items, "fr").format({ n: 1234.5 })).toBe("1\u202f234,5 items");
    const guests =
      "{n, plural, offset:1 =0 {nobody} =1 {just {name}} one {{name} and # other} other {{name} and # others}}";
    expect(new MessageFormat(guests, "en").format({ n: 5, name: "Ann" })).toBe("Ann and 4 others");
    expect(
      new MessageFormat(
        "{n, selectordinal, one {#st} two {#nd} few {#rd} other {#th}}",
        "en",
      ).format({ n: 22 }),
    ).toBe("22nd");
    const who = new MessageFormat("{g, select, female {She} male {He} other {They}} left", "en");
    expect(who.format({ g: "female" })).toBe("She left");
    expect(who.format({ g: "robot" })).toBe("They left");
    // `{n}` is String(n), as in intl-messageformat.
    expect(new MessageFormat("{n} / {b}", "en").format({ n: 12345, b: true })).toBe("12345 / true");
  });

  it("keeps bigints and decimal strings exact", () => {
    // intl-messageformat goes through a float here: "12,345,678,901,234,567,000 items".
    expect(new MessageFormat(items, "en").format({ n: 12345678901234567890n })).toBe(
      "12,345,678,901,234,567,890 items",
    );
    expect(new MessageFormat("{n, number, ::.00}", "en").format({ n: "0.125" })).toBe("0.13");
  });

  it("formats numbers, skeletons and dates", () => {
    setDefaultTimeZone("UTC");
    expect(f("{v, number, ::currency/EUR}", 1234.5, "de")).toBe("1.234,50\u00a0€");
    expect(f("{v, number, percent}", 0.25)).toBe("25%");
    expect(f("{v, number, integer}", 2.5)).toBe("3");
    expect(f("{v, number, ::compact-short}", 12345)).toBe("12K");
    expect(f("{v, number, ::unit/kilometer unit-width-full-name}", 12)).toBe("12 kilometers");
    expect(f("{v, number, ::sign-always group-off}", 12345)).toBe("+12345");
    const d = new Date(Date.UTC(2023, 10, 14, 22, 13, 20));
    expect(f("{v, date, short}", d)).toBe("11/14/23");
    expect(f("{v, date, full}", d)).toBe("Tuesday, November 14, 2023");
    expect(f("{v, time, short}", d)).toBe("10:13\u202fPM");
    expect(f("{v, date, ::yyyyMMMd}", d)).toBe("Nov 14, 2023");
    expect(f("{v, date, long}", d.getTime(), "fr")).toBe("14 novembre 2023");
  });

  it("follows the apostrophe rules", () => {
    expect(
      new MessageFormat("It''s '{'quoted'}' and '#' {n, plural, other {'#' is #}}", "en").format({
        n: 3,
      }),
    ).toBe("It's {quoted} and '#' # is 3");
  });

  it("reports parts and renders tags", () => {
    const m = new MessageFormat("Hi <b>{name}</b>, {n, plural, one {# new} other {# new}}", "en");
    expect(m.formatToParts({ name: "Ann", n: 1200 })).toEqual([
      { type: "literal", value: "Hi " },
      { type: "openTag", value: "<b>", name: "b" },
      { type: "argument", value: "Ann", name: "name" },
      { type: "closeTag", value: "</b>", name: "b" },
      { type: "literal", value: ", " },
      { type: "argument", value: "1,200", name: "n" },
      { type: "literal", value: " new" },
    ]);
    // Without a function, tags stay as written (intl-messageformat throws).
    expect(m.format({ name: "Ann", n: 1 })).toBe("Hi <b>Ann</b>, 1 new");
    expect(m.format({ name: "Ann", n: 1, b: (chunks) => `**${chunks.join("")}**` })).toBe(
      "Hi **Ann**, 1 new",
    );
    const nested = new MessageFormat("<a>x <b>{n}</b></a>", "en");
    expect(nested.format({ n: 2, a: (c) => `[${c.join("")}]`, b: (c) => `(${c.join("")})` })).toBe(
      "[x (2)]",
    );
    expect(new MessageFormat("<b>{n}</b>", "en", { ignoreTag: true }).format({ n: 1 })).toBe(
      "<b>1</b>",
    );
    expect(new MessageFormat("x", "fr-CA").resolvedOptions()).toEqual({ locale: "fr-CA" });
  });

  it("takes custom formats, merged over the built-in styles", () => {
    setDefaultTimeZone("UTC");
    const d = new Date(1_700_000_000_000);
    const money = { number: { money: { style: "currency", currency: "EUR" } } } as const;
    const formats = {
      ...money,
      date: { short: { year: "numeric" }, mine: { dateStyle: "long", timeZone: "Asia/Tokyo" } },
      time: { short: { hour12: false } },
    } as const;
    const fm = (m: string, v: Record<string, number | Date>, l = "en") =>
      new MessageFormat(m, l, { formats }).format(v);
    expect(fm("{n, number, money}", { n: 1234.5 })).toBe("€1,234.50");
    expect(fm("{n, number, money}", { n: 1234.5 }, "de")).toBe("1.234,50 €");
    expect(fm("{d, date, short}", { d })).toBe("11/14/2023");
    expect(fm("{d, date, mine}", { d })).toBe("November 15, 2023");
    expect(fm("{d, time, short}", { d })).toBe("22:13");
    expect(fm("{d, time, mine} {d, time, bogus}", { d })).toBe("11/14/2023 11/14/2023");
    // Built-in styles merge option by option.
    expect(
      new MessageFormat("{n, number, integer} {n, number, currency}", "en", {
        formats: { number: { integer: { style: "percent" }, currency: { currency: "JPY" } } },
      }).format({ n: 2.5 }),
    ).toBe("250% ¥3");
    // The README's example.
    const prices = new MessageFormat("{total, number, money} on {d, date, day}", "de", {
      formats: {
        number: { money: { style: "currency", currency: "EUR" } },
        date: { day: { dateStyle: "long", timeZone: "Europe/Berlin" } },
      },
    });
    expect(prices.format({ total: 1234.5, d: new Date("2026-12-10T12:00Z") })).toBe(
      "1.234,50 € on 10. Dezember 2026",
    );
    // intl-messageformat's argument order: (message, locales, formats, { ignoreTag }).
    expect(
      new MessageFormat("<b>{n, number, money}</b>", "en", money, { ignoreTag: true }).format({
        n: 1,
      }),
    ).toBe("<b>€1.00</b>");
    expect(new MessageFormat("{n, number, money}", "en", money).format({ n: 1 })).toBe("€1.00");
    // The bags go through the same option checks as NumberFormat and DateTimeFormat.
    expect(
      () =>
        new MessageFormat("{n, number, x}", "en", {
          formats: { number: { x: { style: "bogus" as "decimal" } } },
        }),
    ).toThrow(RangeError);
    expect(
      () =>
        new MessageFormat("{n, number, x}", "en", {
          formats: { number: { x: { useGrouping: Symbol() as never } } },
        }),
    ).toThrow(TypeError);
    expect(
      () =>
        new MessageFormat("{d, date, x}", "en", {
          formats: { date: { x: { timeZone: "Nowhere/Zone" } } },
        }),
    ).toThrow(RangeError);
    expect(
      () => new MessageFormat("{n}", "en", { formats: { number: { x: 5 as never } } }),
    ).toThrow(TypeError);
  });

  it("throws SyntaxError with a position, and TypeError for a missing value", () => {
    expect(() => new MessageFormat("{n, plural, one {a}}", "en")).toThrow(
      new SyntaxError(
        "MISSING_OTHER_CLAUSE: plural and select arguments need an `other {…}` option (at line 1, column 20)",
      ),
    );
    expect(() => new MessageFormat("hello\n{x, foo}", "en")).toThrow(/at line 2, column 5/);
    expect(() => new MessageFormat("{n}", "en").format({})).toThrow(TypeError);
    expect(() => new MessageFormat("{n, number, currency}", "en")).toThrow(TypeError);
    expect(() => new MessageFormat(5 as never)).toThrow(TypeError);
  });
});
