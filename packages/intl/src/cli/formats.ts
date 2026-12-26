/**
 * Interchange formats for translators: XLIFF 2.0 and gettext PO. MessageFormat syntax stays
 * as text inside them, escaped for the format.
 */
import { CliError } from "./project.ts";
import { childElements, escapeAttribute, escapeText, localName, parseXml, textOf } from "./xml.ts";

/** One message, as exported. */
export interface ExportUnit {
  /** The message ID. */
  id: string;
  /** Its namespace. */
  ns: string;
  /** The source message. */
  source: string;
  /** The translation, if there is one. */
  target?: string;
  /** The note for translators. */
  description?: string;
  /** The translation's state. */
  state: "new" | "translated" | "needs-review" | "final";
}

/** One translation, as imported. */
export interface ImportUnit {
  /** The message ID. */
  id: string;
  /** The translation. */
  target: string;
  /** The source message it was translated from, when the file says. */
  source?: string;
  /** Its state. */
  state: "translated" | "needs-review" | "final";
}

/** A parsed interchange file. */
export interface ImportFile {
  /** The target locale the file names, if any. */
  locale?: string;
  /** The source locale the file names, if any. */
  sourceLocale?: string;
  /** The translations. */
  units: ImportUnit[];
  /** Entries that were skipped, and why. */
  skipped: { id: string; reason: string }[];
}

// ---------------------------------------------------------------------------------------------
// XLIFF 2.0

/** The XLIFF 2.0 namespace. */
export const XLIFF_NS = "urn:oasis:names:tc:xliff:document:2.0";

const XLIFF_STATE = {
  new: "initial",
  "needs-review": "initial",
  translated: "translated",
  final: "final",
} as const;

/** Writes an XLIFF 2.0 document with one `<file>` per namespace. */
export function writeXliff(
  sourceLocale: string,
  locale: string,
  units: readonly ExportUnit[],
): string {
  const a = escapeAttribute;
  const t = escapeText;
  const lines = [
    '<?xml version="1.0" encoding="UTF-8"?>',
    `<xliff xmlns="${XLIFF_NS}" version="2.0" srcLang="${a(sourceLocale)}" trgLang="${a(locale)}">`,
  ];
  const byNs = new Map<string, ExportUnit[]>();
  for (const u of units) {
    byNs.set(u.ns, [...(byNs.get(u.ns) ?? []), u]);
  }
  for (const [ns, group] of byNs) {
    lines.push(`  <file id="${a(ns)}">`);
    for (const u of group) {
      lines.push(`    <unit id="${a(u.id)}">`);
      if (u.description !== undefined) {
        lines.push(
          "      <notes>",
          `        <note category="description">${t(u.description)}</note>`,
          "      </notes>",
        );
      }
      const state = u.target === undefined ? "initial" : XLIFF_STATE[u.state];
      lines.push(`      <segment state="${state}">`);
      lines.push(`        <source xml:space="preserve">${t(u.source)}</source>`);
      if (u.target !== undefined) {
        lines.push(`        <target xml:space="preserve">${t(u.target)}</target>`);
      }
      lines.push("      </segment>", "    </unit>");
    }
    lines.push("  </file>");
  }
  lines.push("</xliff>", "");
  return lines.join("\n");
}

/** Reads an XLIFF 2.0 document. */
export function readXliff(text: string): ImportFile {
  const root = parseXml(text);
  if (localName(root.name) !== "xliff") {
    throw new CliError("Not an XLIFF document: the root isn't <xliff>");
  }
  const version = root.attributes.get("version");
  if (version === undefined || !version.startsWith("2.")) {
    throw new CliError(`Only XLIFF 2 is supported; this is version ${version ?? "unknown"}`);
  }
  const trgLang = root.attributes.get("trgLang");
  const srcLang = root.attributes.get("srcLang");
  const out: ImportFile = {
    ...(trgLang === undefined ? {} : { locale: trgLang }),
    ...(srcLang === undefined ? {} : { sourceLocale: srcLang }),
    units: [],
    skipped: [],
  };
  const units = (el: ReturnType<typeof parseXml>): ReturnType<typeof parseXml>[] =>
    childElements(el).flatMap((c) =>
      localName(c.name) === "unit" ? [c] : localName(c.name) === "group" ? units(c) : [],
    );
  for (const file of childElements(root, "file")) {
    for (const unit of units(file)) {
      const id = unit.attributes.get("id");
      if (id === undefined) {
        continue;
      }
      try {
        let source = "";
        let target: string | undefined;
        let state: string | undefined;
        for (const segment of childElements(unit).filter((c) =>
          ["segment", "ignorable"].includes(localName(c.name)),
        )) {
          state ??= segment.attributes.get("state");
          for (const s of childElements(segment, "source")) {
            source += textOf(s);
          }
          for (const tg of childElements(segment, "target")) {
            target = (target ?? "") + textOf(tg);
          }
        }
        if (target === undefined || target === "") {
          continue;
        }
        out.units.push({
          id,
          target,
          source,
          state:
            state === "final"
              ? "final"
              : state === "initial" || state === undefined
                ? "needs-review"
                : "translated",
        });
      } catch (e) {
        out.skipped.push({ id, reason: (e as Error).message });
      }
    }
  }
  return out;
}

// ---------------------------------------------------------------------------------------------
// gettext PO

/** Escapes a PO string's content (without the quotes). */
export function escapePo(s: string): string {
  // oxlint-disable-next-line no-control-regex
  return s.replace(/[\\"\n\t\r\u0000-\u001f\u007f]/g, (c) => {
    switch (c) {
      case "\\":
        return "\\\\";
      case '"':
        return '\\"';
      case "\n":
        return "\\n";
      case "\t":
        return "\\t";
      case "\r":
        return "\\r";
      default:
        return `\\${c.charCodeAt(0).toString(8).padStart(3, "0")}`;
    }
  });
}

/** A PO keyword and its string, split after each newline when there's more than one line. */
function poString(keyword: string, s: string): string[] {
  const parts = s.split(/(?<=\n)/);
  if (parts.length <= 1) {
    return [`${keyword} "${escapePo(s)}"`];
  }
  return [`${keyword} ""`, ...parts.map((p) => `"${escapePo(p)}"`)];
}

/** Writes a PO file: `msgctxt` is the ID, `msgid` the source, `msgstr` the translation. */
export function writePo(
  sourceLocale: string,
  locale: string,
  units: readonly ExportUnit[],
): string {
  const lines = [
    `# ${locale} translations, from ${sourceLocale}, exported by torso-intl.`,
    "# msgctxt is the message ID; messages are Unicode MessageFormat.",
    'msgid ""',
    'msgstr ""',
    `"Language: ${escapePo(locale)}\\n"`,
    '"MIME-Version: 1.0\\n"',
    '"Content-Type: text/plain; charset=UTF-8\\n"',
    '"Content-Transfer-Encoding: 8bit\\n"',
    '"X-Generator: torso-intl\\n"',
    `"X-Source-Language: ${escapePo(sourceLocale)}\\n"`,
  ];
  for (const u of units) {
    lines.push("");
    if (u.description !== undefined) {
      for (const l of u.description.split("\n")) {
        lines.push(`#. ${l}`.trimEnd());
      }
    }
    if (u.target !== undefined && u.state === "needs-review") {
      lines.push("#, fuzzy");
    }
    lines.push(
      ...poString("msgctxt", u.id),
      ...poString("msgid", u.source),
      ...poString("msgstr", u.target ?? ""),
    );
  }
  lines.push("");
  return lines.join("\n");
}

const PO_ESCAPES: Record<string, string> = {
  n: "\n",
  t: "\t",
  r: "\r",
  a: "\x07",
  b: "\b",
  f: "\f",
  v: "\v",
  "\\": "\\",
  '"': '"',
  "?": "?",
  "'": "'",
};

/** Reads one quoted PO string (`"…"`), with C escapes. */
export function unquotePo(token: string, line: number): string {
  const m = /^"((?:[^"\\]|\\.)*)"$/s.exec(token.trim());
  if (m === null) {
    throw new CliError(`PO line ${line}: expected a quoted string`);
  }
  return m[1]!.replace(/\\(x[0-9A-Fa-f]{1,2}|[0-7]{1,3}|.)/g, (_, e: string) => {
    if (e[0] === "x") {
      return String.fromCharCode(parseInt(e.slice(1), 16));
    }
    if (/^[0-7]/.test(e)) {
      return String.fromCharCode(parseInt(e, 8));
    }
    const known = PO_ESCAPES[e];
    if (known === undefined) {
      throw new CliError(`PO line ${line}: unknown escape \\${e}`);
    }
    return known;
  });
}

const fresh = (line: number): PoEntry => ({
  flags: new Set(),
  obsolete: false,
  plural: false,
  line,
});

interface PoEntry {
  flags: Set<string>;
  obsolete: boolean;
  msgctxt?: string;
  msgid?: string;
  msgstr?: string;
  plural: boolean;
  line: number;
}

/** Reads a PO file. Entries need a `msgctxt` (the ID); plural forms aren't supported. */
export function readPo(text: string): ImportFile {
  const out: ImportFile = { units: [], skipped: [] };
  const entries: PoEntry[] = [];
  let cur: PoEntry | undefined;
  let field: "msgctxt" | "msgid" | "msgstr" | "other" | undefined;
  const start = (line: number) => {
    if (cur === undefined || cur.msgstr !== undefined || cur.plural) {
      if (cur !== undefined) {
        entries.push(cur);
      }
      cur = fresh(line);
    }
    return cur;
  };
  const lines = text.replace(/^﻿/, "").split(/\r?\n/);
  for (const [i, raw] of lines.entries()) {
    const n = i + 1;
    const line = raw.trim();
    if (line === "") {
      if (cur !== undefined) {
        entries.push(cur);
      }
      cur = undefined;
      field = undefined;
      continue;
    }
    if (line.startsWith("#")) {
      const e = start(n);
      if (line.startsWith("#,")) {
        for (const f of line.slice(2).split(",")) {
          e.flags.add(f.trim());
        }
      } else if (line.startsWith("#~")) {
        e.obsolete = true;
      }
      field = undefined;
      continue;
    }
    const kw = /^(msgctxt|msgid_plural|msgid|msgstr(?:\[\d+\])?)\s+(.*)$/.exec(line);
    if (kw !== null) {
      const [, keyword, rest] = kw;
      const value = unquotePo(rest!, n);
      if (keyword === "msgctxt" || keyword === "msgid") {
        const e = start(n);
        if (e[keyword] !== undefined || (keyword === "msgctxt" && e.msgid !== undefined)) {
          throw new CliError(`PO line ${n}: unexpected ${keyword}`);
        }
        e[keyword] = value;
        field = keyword;
      } else if (keyword === "msgstr") {
        if (cur === undefined) {
          throw new CliError(`PO line ${n}: msgstr without msgid`);
        }
        cur.msgstr = value;
        field = "msgstr";
      } else {
        if (cur === undefined) {
          throw new CliError(`PO line ${n}: ${keyword} without msgid`);
        }
        cur.plural = true;
        field = "other";
      }
      continue;
    }
    if (line.startsWith('"')) {
      if (field === undefined || cur === undefined) {
        throw new CliError(`PO line ${n}: a string outside an entry`);
      }
      if (field !== "other") {
        cur[field] = (cur[field] ?? "") + unquotePo(line, n);
      }
      continue;
    }
    throw new CliError(`PO line ${n}: can't read ${JSON.stringify(line.slice(0, 40))}`);
  }
  if (cur !== undefined) {
    entries.push(cur);
  }

  for (const e of entries) {
    if (e.obsolete || e.msgid === undefined) {
      continue;
    }
    if (e.msgctxt === undefined) {
      if (e.msgid === "") {
        const lang = /^Language:\s*(.+)$/m.exec(e.msgstr ?? "");
        if (lang !== null) {
          out.locale = lang[1]!.trim();
        }
        const src = /^X-Source-Language:\s*(.+)$/m.exec(e.msgstr ?? "");
        if (src !== null) {
          out.sourceLocale = src[1]!.trim();
        }
      } else {
        out.skipped.push({
          id: e.msgid,
          reason: `line ${e.line}: no msgctxt, which holds the message ID`,
        });
      }
      continue;
    }
    if (e.plural) {
      out.skipped.push({
        id: e.msgctxt,
        reason: "gettext plural forms aren't supported: use MessageFormat plurals",
      });
      continue;
    }
    if (e.msgstr === undefined || e.msgstr === "") {
      continue;
    }
    out.units.push({
      id: e.msgctxt,
      target: e.msgstr,
      source: e.msgid,
      state: e.flags.has("fuzzy") ? "needs-review" : "translated",
    });
  }
  return out;
}
