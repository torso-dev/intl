import { afterEach, describe, expect, it } from "vitest";

import { DurationFormat } from "../src/index.web.ts";
import { install, polyfill, uninstall } from "../src/intl.web.ts";

// Node 22 has no Intl.DurationFormat; these were cross-checked against the spec algorithm as
// @formatjs/intl-durationformat runs it over Node's Intl (CLDR 48), which agrees.
describe("DurationFormat", () => {
  const hms = { hours: 1, minutes: 2, seconds: 3 };

  it("formats every style", () => {
    expect(new DurationFormat("en").format(hms)).toBe("1 hr, 2 min, 3 sec");
    expect(new DurationFormat("en", { style: "long" }).format(hms)).toBe(
      "1 hour, 2 minutes, 3 seconds",
    );
    expect(new DurationFormat("en", { style: "narrow" }).format(hms)).toBe("1h 2m 3s");
    expect(new DurationFormat("en", { style: "digital" }).format(hms)).toBe("1:02:03");
    expect(new DurationFormat("da", { style: "digital" }).format(hms)).toBe("1.02.03");
    expect(new DurationFormat("de", { style: "long" }).format(hms)).toBe(
      "1 Stunde, 2 Minuten und 3 Sekunden",
    );
    expect(
      new DurationFormat("en", { style: "digital", fractionalDigits: 2 }).format({
        ...hms,
        milliseconds: 456,
      }),
    ).toBe("1:02:03.45");
    expect(new DurationFormat("en", { hours: "numeric" }).format({ days: 1, ...hms })).toBe(
      "1 day, 1:02:03",
    );
  });

  it("carries the sign on the first unit", () => {
    expect(
      new DurationFormat("en", { style: "digital" }).format({
        hours: -1,
        minutes: -2,
        seconds: -3,
      }),
    ).toBe("-1:02:03");
    expect(new DurationFormat("en", { style: "digital" }).format({ minutes: -2 })).toBe("-0:02:00");
  });

  it("reports parts with their unit", () => {
    expect(
      new DurationFormat("en", { style: "long" }).formatToParts({ hours: 1, minutes: 2 }),
    ).toEqual([
      { type: "integer", value: "1", unit: "hour" },
      { type: "literal", value: " ", unit: "hour" },
      { type: "unit", value: "hour", unit: "hour" },
      { type: "literal", value: ", " },
      { type: "integer", value: "2", unit: "minute" },
      { type: "literal", value: " ", unit: "minute" },
      { type: "unit", value: "minutes", unit: "minute" },
    ]);
  });

  it("resolves options like Intl", () => {
    expect(new DurationFormat("en", { style: "digital" }).resolvedOptions()).toEqual({
      locale: "en",
      numberingSystem: "latn",
      style: "digital",
      years: "short",
      yearsDisplay: "auto",
      months: "short",
      monthsDisplay: "auto",
      weeks: "short",
      weeksDisplay: "auto",
      days: "short",
      daysDisplay: "auto",
      hours: "numeric",
      hoursDisplay: "always",
      minutes: "2-digit",
      minutesDisplay: "always",
      seconds: "2-digit",
      secondsDisplay: "always",
      milliseconds: "numeric",
      millisecondsDisplay: "auto",
      microseconds: "numeric",
      microsecondsDisplay: "auto",
      nanoseconds: "numeric",
      nanosecondsDisplay: "auto",
    });
    expect(
      new DurationFormat("en", { fractionalDigits: 3 }).resolvedOptions().fractionalDigits,
    ).toBe(3);
    expect(Object.prototype.toString.call(new DurationFormat())).toBe(
      "[object Intl.DurationFormat]",
    );
  });

  it("validates like ToDurationRecord and GetDurationUnitOptions", () => {
    const df = new DurationFormat("en");
    expect(() => df.format("PT1H" as never)).toThrow(RangeError);
    expect(() => df.format(5 as never)).toThrow(TypeError);
    expect(() => df.format(null as never)).toThrow(TypeError);
    expect(() => df.format({})).toThrow(TypeError);
    expect(() => df.format({ hours: 1.5 })).toThrow(RangeError);
    expect(() => df.format({ hours: 1, minutes: -1 })).toThrow(RangeError);
    expect(() => df.format({ years: 2 ** 32 })).toThrow(RangeError);
    expect(() => df.format({ seconds: 2 ** 53 })).toThrow(RangeError);
    expect(() => df.format({ hours: 1n as never })).toThrow(TypeError);
    expect(df.format({ hours: "2" as never })).toBe("2 hr");
    expect(() => new DurationFormat("en", { style: "bogus" as never })).toThrow(RangeError);
    expect(() => new DurationFormat("en", { fractionalDigits: 10 })).toThrow(RangeError);
    expect(() => new DurationFormat("en", { hours: "numeric", minutes: "long" })).toThrow(
      RangeError,
    );
    expect(() => new DurationFormat("en", 5 as never)).toThrow(TypeError);
  });
});

describe("Intl.DurationFormat", () => {
  afterEach(() => uninstall());

  const intl = Intl as unknown as Record<string, unknown>;
  const host = intl["DurationFormat"];

  it("is installed", () => {
    install();
    const Ctor = intl["DurationFormat"] as typeof DurationFormat;
    expect(new Ctor("en", { style: "digital" }).format({ minutes: 5 })).toBe("0:05:00");
    uninstall();
    expect(intl["DurationFormat"]).toBe(host);
  });

  // Node 22 has none; newer runtimes keep their own under polyfill().
  it.skipIf(host !== undefined)("is polyfilled where the runtime has none", () => {
    polyfill();
    expect(new (intl["DurationFormat"] as typeof DurationFormat)("en").format({ hours: 2 })).toBe(
      "2 hr",
    );
    delete intl["DurationFormat"];
  });
});
