import { describe, expect, it } from "vitest";

import { readPo, readXliff, writePo, writeXliff, type ExportUnit } from "../../src/cli/formats.ts";
import { sourceHash, type Project } from "../../src/cli/project.ts";
import { syncExport, syncImport } from "../../src/cli/sync.ts";
import { MAX_XML_SIZE, XmlError, parseXml } from "../../src/cli/xml.ts";
import { fixture, readJson, write } from "./helpers.ts";

/** A source message and translation with everything the formats escape. */
const SOURCE = `Tags <b> & "double" 'single'\nsecond line \\{literal\\} {$name}\ttab`;
const TARGET = `Balises <b> & « "double" » 'simple'\r\ndeuxième ligne \\{littéral\\} {$name}\ttab`;

function withTricky(p: Project, translated: boolean): void {
  const en = readJson(p, "locales/en/common.json");
  en.messages.tricky = { message: SOURCE, description: 'For <translators> & "you"\nline 2' };
  write(p, "locales/en/common.json", JSON.stringify(en, null, 2));
  if (!translated) {
    return;
  }
  const fr = readJson(p, "locales/fr/common.json");
  fr.messages.tricky = { message: TARGET, state: "translated", sourceHash: sourceHash(SOURCE) };
  write(p, "locales/fr/common.json", JSON.stringify(fr, null, 2));
}

describe.each(["xliff", "po", "json"] as const)("sync %s", (format) => {
  it("round-trips through export and import", () => {
    const from = fixture();
    withTricky(from, true);
    const exported = syncExport(from, { format, locale: "fr", out: "translations" });
    expect(exported.path).toBe(`translations/fr.${format === "xliff" ? "xlf" : format}`);

    const to = fixture();
    withTricky(to, false);
    // Flat JSON doesn't say which locale it's for; XLIFF and PO do.
    const r = syncImport(to, {
      file: `${from.root}/${exported.path}`,
      ...(format === "json" ? { locale: "fr" } : {}),
    });
    expect(r.rejected).toEqual([]);
    const fr = readJson(to, "locales/fr/common.json").messages;
    expect(fr.tricky.message).toBe(TARGET);
    expect(fr.tricky.state).toBe("translated");
    expect(fr.tricky.sourceHash).toBe(sourceHash(SOURCE));
    // Stale on export comes back as needs-review (not for flat JSON, which has no states).
    const checkout = readJson(to, "locales/fr/cart.json").messages["cart.checkout"];
    expect(checkout.state).toBe(format === "json" ? "translated" : "needs-review");
  });
});

describe("sync import", () => {
  it("accepts only IDs from the source and messages that parse", () => {
    const p = fixture();
    write(
      p,
      "fr.json",
      JSON.stringify({ hello: "Salut {$name}", nope: "Inconnu", "cart.total": "Total {$" }),
    );
    const r = syncImport(p, { file: "fr.json", locale: "fr" });
    expect(r.exitCode).toBe(1);
    expect(r.imported).toEqual(["hello"]);
    expect(r.rejected.map((x) => x.id)).toEqual(["nope", "cart.total"]);
    expect(r.rejected[0]!.reason).toBe("isn't in the source catalogue");
    expect(r.rejected[1]!.reason).toMatch(/expected/);
    expect(readJson(p, "locales/fr/common.json").messages.hello).toEqual({
      message: "Salut {$name}",
      state: "translated",
      sourceHash: sourceHash("Hello {$name}!"),
    });
  });

  it("marks a translation of an older source message as needs-review", () => {
    const p = fixture();
    const xliff = writeXliff("en", "fr", [
      {
        id: "hello",
        ns: "common",
        source: "Hello there {$name}!",
        target: "Salut {$name}",
        state: "translated",
      },
    ]);
    write(p, "fr.xlf", xliff);
    syncImport(p, { file: "fr.xlf" });
    const hello = readJson(p, "locales/fr/common.json").messages.hello;
    expect(hello.state).toBe("needs-review");
    expect(hello.sourceHash).toBe(sourceHash("Hello there {$name}!"));
  });

  it("refuses the source locale and files for another locale", () => {
    const p = fixture();
    write(p, "x.xlf", writeXliff("en", "pl", []));
    expect(() => syncImport(p, { file: "x.xlf", locale: "fr" })).toThrow(/is for pl, not fr/);
    expect(() => syncExport(p, { locale: "en" })).toThrow(/source locale/);
    expect(() => syncExport(p, { locale: "de" })).toThrow(/isn't in the config's locales/);
  });
});

describe("XLIFF", () => {
  const units: ExportUnit[] = [
    {
      id: 'a"<&>',
      ns: "common",
      source: SOURCE,
      target: TARGET,
      description: "d & <e>",
      state: "final",
    },
    { id: "b", ns: "cart", source: "B", state: "new" },
  ];

  it("writes XLIFF 2.0", () => {
    const x = writeXliff("en", "fr", units);
    expect(x).toContain(
      '<xliff xmlns="urn:oasis:names:tc:xliff:document:2.0" version="2.0" srcLang="en" trgLang="fr">',
    );
    expect(x).toContain('<unit id="a&quot;&lt;&amp;&gt;">');
    expect(x).toContain('<note category="description">d &amp; &lt;e&gt;</note>');
    expect(x).toContain('<segment state="final">');
    expect(x).toContain("&lt;b&gt; &amp; \"double\" 'single'\nsecond line");
    expect(x).toContain("\r".replace("\r", "&#13;"));
    expect(x).toContain('<file id="cart">\n    <unit id="b">\n      <segment state="initial">');
  });

  it("reads back what it writes", () => {
    const r = readXliff(writeXliff("en", "fr", units));
    expect(r.locale).toBe("fr");
    expect(r.sourceLocale).toBe("en");
    expect(r.units).toEqual([{ id: 'a"<&>', source: SOURCE, target: TARGET, state: "final" }]);
  });

  it("reads CDATA, character references and groups", () => {
    const r = readXliff(`<?xml version="1.0"?>
<!-- a comment -->
<xliff xmlns="${"urn:oasis:names:tc:xliff:document:2.0"}" version="2.0" srcLang="en" trgLang="fr">
  <file id="f"><group id="g"><unit id="x"><segment state="reviewed">
    <source>S</source>
    <target><![CDATA[<b>{$n}</b> & ]]>&#x1F600;&#233;&apos;</target>
  </segment></unit></group></file>
</xliff>`);
    expect(r.units).toEqual([
      { id: "x", source: "S", target: "<b>{$n}</b> & 😀é'", state: "translated" },
    ]);
  });

  it("refuses DOCTYPE, entities and oversized input", () => {
    const bomb = `<?xml version="1.0"?>
<!DOCTYPE lolz [<!ENTITY lol "lol"><!ENTITY lol2 "&lol;&lol;">]>
<xliff version="2.0"><file id="f"/></xliff>`;
    expect(() => parseXml(bomb)).toThrow(XmlError);
    expect(() => parseXml(bomb)).toThrow(/Document type declarations/);
    expect(() => parseXml('<x><!ENTITY e "x"></x>')).toThrow(/aren't allowed/);
    expect(() => parseXml("<x>&lol;</x>")).toThrow(/Unknown entity &lol;/);
    expect(() => parseXml("<x>&#0;</x>")).toThrow(/isn't a character XML allows/);
    expect(() => parseXml("<x>a & b</x>")).toThrow(/bare &/);
    expect(() => parseXml("<x><y></x>")).toThrow(/closes/);
    expect(() => parseXml(`<x>${" ".repeat(MAX_XML_SIZE)}</x>`)).toThrow(/larger than 32 MB/);
    expect(() => parseXml("<a/><b/>")).toThrow(/one root/);
  });
});

describe("PO", () => {
  it("escapes, splits lines and marks fuzzy entries", () => {
    const po = writePo("en", "fr", [
      {
        id: "a",
        ns: "common",
        source: "One\nTwo",
        target: 'Un "1"\\\nDeux\t\u0001',
        description: "Line 1\nLine 2",
        state: "needs-review",
      },
    ]);
    expect(po).toContain('"Language: fr\\n"');
    expect(po).toContain(
      [
        "#. Line 1",
        "#. Line 2",
        "#, fuzzy",
        'msgctxt "a"',
        'msgid ""',
        '"One\\n"',
        '"Two"',
        'msgstr ""',
        '"Un \\"1\\"\\\\\\n"',
        '"Deux\\t\\001"',
      ].join("\n"),
    );
    const back = readPo(po);
    expect(back.locale).toBe("fr");
    expect(back.units).toEqual([
      { id: "a", source: "One\nTwo", target: 'Un "1"\\\nDeux\t\u0001', state: "needs-review" },
    ]);
  });

  it("reads entries without msgctxt or with plural forms as skipped", () => {
    const r = readPo(
      [
        'msgid "x"',
        'msgstr "y"',
        "",
        'msgctxt "p"',
        'msgid "a"',
        'msgid_plural "as"',
        'msgstr[0] "b"',
        "",
      ].join("\n"),
    );
    expect(r.units).toEqual([]);
    expect(r.skipped.map((s) => s.id)).toEqual(["x", "p"]);
  });
});
