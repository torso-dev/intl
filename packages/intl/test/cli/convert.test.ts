import { describe, expect, it } from "vitest";

import { convert, convertFormatjs } from "../../src/cli/convert.ts";
import { sourceHash } from "../../src/cli/project.ts";
import { call, engine, toArguments } from "../../src/engine.ts";
import { formatMessage } from "../../src/index.ts";
import { fixture, readJson, write } from "./helpers.ts";

const mf1 = (source: string, locale: string, values: Record<string, number>) =>
  call(() => new (engine().IntlMessage)(source, "mf1").format([locale], toArguments(values), false))
    .text;

describe("convert", () => {
  it("rewrites MF1 entries as MF2 that formats the same", () => {
    const p = fixture();
    const enBefore = readJson(p, "locales/en/common.json").messages.files.message;
    const frBefore = readJson(p, "locales/fr/common.json").messages.files.message;
    const r = convert(p);
    expect(r.exitCode).toBe(0);
    expect(r.converted).toEqual(["locales/en/common.json:files", "locales/fr/common.json:files"]);

    const en = readJson(p, "locales/en/common.json").messages.files;
    const fr = readJson(p, "locales/fr/common.json").messages.files;
    expect(en).toBe(
      ".local $count_plural = {$count :number}\n.match $count_plural\none {{{$count_plural} file}}\n* {{{$count_plural} files}}",
    );
    expect(fr.syntax).toBeUndefined();
    for (const count of [0, 1, 2, 1500]) {
      for (const [locale, before, after] of [
        ["en", enBefore, en],
        ["fr", frBefore, fr.message],
      ] as const) {
        expect(formatMessage(after, locale, { count }, { bidi: false }).text).toBe(
          mf1(before, locale, { count }),
        );
      }
    }
    // The French translation followed the source's new text, so it isn't stale.
    expect(fr.sourceHash).toBe(sourceHash(en));
    expect(convert(p, { check: true }).exitCode).toBe(0);
  });

  it("reports entries it can't convert and leaves them as they were", () => {
    const p = fixture();
    const broken = { message: "{n, plural, one {# x}}", syntax: "mf1" };
    write(p, "locales/ar/common.json", JSON.stringify({ v: 1, messages: { files: broken } }));
    const r = convert(p, { files: ["locales/ar/common.json"] });
    expect(r.exitCode).toBe(1);
    expect(r.failed).toEqual([
      { path: "locales/ar/common.json", id: "files", reason: expect.stringMatching(/other/) },
    ]);
    expect(r.lines[0]).toMatch(/^locales\/ar\/common\.json:files: can't convert: /);
    expect(readJson(p, "locales/ar/common.json").messages.files).toEqual(broken);
  });

  it("imports formatjs messages", () => {
    const p = fixture();
    write(
      p,
      "en.json",
      JSON.stringify({
        "profile.title": { defaultMessage: "{name}'s profile", description: "Page title" },
        "profile.posts": "{n, plural, one {# post} other {# posts}}",
        "profile.bad": "{n, plural, one {x}",
      }),
    );
    const r = convertFormatjs(p, { file: "en.json", locale: "en" });
    expect(r.converted).toEqual(["en.json:profile.title", "en.json:profile.posts"]);
    expect(r.failed.map((f) => f.id)).toEqual(["profile.bad"]);
    const profile = readJson(p, "locales/en/profile.json").messages;
    expect(profile["profile.title"]).toEqual({
      message: "{$name}'s profile",
      description: "Page title",
    });
    expect(formatMessage(profile["profile.posts"], "en", { n: 1 }, { bidi: false }).text).toBe(
      "1 post",
    );

    write(p, "fr.json", JSON.stringify({ "profile.title": "Profil de {name}" }));
    convertFormatjs(p, { file: "fr.json", locale: "fr", ns: "profile" });
    expect(readJson(p, "locales/fr/profile.json").messages["profile.title"]).toEqual({
      message: "Profil de {$name}",
      state: "translated",
      sourceHash: sourceHash("{$name}'s profile"),
    });
  });
});
