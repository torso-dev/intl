/**
 * `torso-intl sync export|import`: hands catalogues to translators as XLIFF 2.0, gettext PO or
 * flat JSON, and reads their work back. JSON catalogues stay the source of truth.
 */
import { readFileSync, statSync } from "node:fs";
import { extname, join, resolve } from "node:path";

import { reviewReason } from "./check.ts";
import {
  readPo,
  readXliff,
  writePo,
  writeXliff,
  type ExportUnit,
  type ImportFile,
  type ImportUnit,
} from "./formats.ts";
import { messageInfo } from "./messages.ts";
import {
  CliError,
  checkLocale,
  compact,
  display,
  jsonText,
  messageOf,
  objectOf,
  parseCatalogue,
  readCatalogue,
  readSource,
  saveCatalogue,
  sourceHash,
  syntaxOf,
  validId,
  writeInside,
  type Catalogue,
  type Project,
} from "./project.ts";
import { MAX_XML_SIZE } from "./xml.ts";

/** An interchange format. */
export type SyncFormat = "xliff" | "po" | "json";

const EXTENSIONS: Record<SyncFormat, string> = { xliff: ".xlf", po: ".po", json: ".json" };

/** What `sync export` produced. */
export interface ExportResult {
  /** 0. */
  exitCode: number;
  /** What to print (to standard error when the file goes to standard output). */
  lines: string[];
  /** The exported document. */
  content: string;
  /** Where it was written, relative to the project, with `out`. */
  path?: string;
}

function targetLocale(project: Project, locale: string | undefined): string {
  if (locale === undefined) {
    throw new CliError("Give the locale with --locale <locale>", 2);
  }
  checkLocale(locale, "--locale");
  if (locale === project.config.sourceLocale) {
    throw new CliError(`${locale} is the source locale: sync is for translations`);
  }
  if (!project.config.locales.includes(locale)) {
    throw new CliError(
      `${locale} isn't in the config's locales (${project.config.locales.join(", ")})`,
    );
  }
  return locale;
}

/** The messages to export for a locale: every source message, with its translation if any. */
export function exportUnits(project: Project, locale: string): ExportUnit[] {
  const source = readSource(project);
  const units: ExportUnit[] = [];
  for (const ns of [...source.catalogues.keys()].toSorted()) {
    const src = source.catalogues.get(ns)!;
    const target = readCatalogue(project, locale, ns);
    for (const [id, entry] of src.messages) {
      const t = target.messages.get(id);
      const description = typeof entry === "object" ? entry.description : undefined;
      const state =
        t === undefined
          ? "new"
          : reviewReason(t, entry) !== undefined
            ? "needs-review"
            : typeof t === "object" && t.state === "final"
              ? "final"
              : "translated";
      units.push({
        id,
        ns,
        source: messageOf(entry),
        ...(t === undefined ? {} : { target: messageOf(t) }),
        ...(description === undefined ? {} : { description }),
        state,
      });
    }
  }
  return units;
}

/** Runs `sync export`. With `out` (a directory in the project), writes `<out>/<locale>.<ext>`. */
export function syncExport(
  project: Project,
  options: { format?: string; locale?: string; out?: string },
): ExportResult {
  const format = options.format ?? "xliff";
  if (!(format in EXTENSIONS)) {
    throw new CliError(`--format must be xliff, po or json, not ${format}`, 2);
  }
  const locale = targetLocale(project, options.locale);
  const units = exportUnits(project, locale);
  const { sourceLocale } = project.config;
  let content: string;
  if (format === "xliff") {
    content = writeXliff(sourceLocale, locale, units);
  } else if (format === "po") {
    content = writePo(sourceLocale, locale, units);
  } else {
    const flat = Object.create(null) as Record<string, string>;
    for (const u of units) {
      if (u.target !== undefined) {
        flat[u.id] = u.target;
      }
    }
    content = jsonText(flat);
  }
  const translated = units.filter((u) => u.target !== undefined).length;
  const review = units.filter((u) => u.state === "needs-review").length;
  const lines = [
    `Exported ${units.length} message(s) for ${locale}: ${translated} translated, ${review} to review.`,
  ];
  if (options.out === undefined) {
    return { exitCode: 0, lines, content };
  }
  const path = join(options.out, `${locale}${EXTENSIONS[format as SyncFormat]}`);
  writeInside(project, path, content);
  const rel = display(project, resolve(project.root, path));
  lines.push(`Wrote ${rel}.`);
  return { exitCode: 0, lines, content, path: rel };
}

/** Reads a flat `{ id: translation }` JSON object or a catalogue. */
export function readJsonTranslations(text: string, name: string): ImportFile {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (e) {
    throw new CliError(`${name}: not valid JSON: ${(e as Error).message}`);
  }
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) {
    throw new CliError(`${name}: expected a JSON object`);
  }
  const out: ImportFile = { units: [], skipped: [] };
  const r = raw as Record<string, unknown>;
  if (typeof r["messages"] === "object" && r["messages"] !== null) {
    const cat = parseCatalogue(text, name);
    const locale = cat.head.find(([k]) => k === "locale")?.[1];
    if (typeof locale === "string") {
      out.locale = locale;
    }
    for (const [id, entry] of cat.messages) {
      const message = messageOf(entry);
      if (message === "") {
        continue;
      }
      const state = typeof entry === "object" ? entry.state : undefined;
      out.units.push({
        id,
        target: message,
        state: state === "needs-review" || state === "final" ? state : "translated",
      });
    }
    return out;
  }
  for (const [id, value] of Object.entries(r)) {
    if (typeof value !== "string") {
      out.skipped.push({ id, reason: "isn't a string" });
    } else if (value !== "") {
      out.units.push({ id, target: value, state: "translated" });
    }
  }
  return out;
}

/** What `sync import` did. */
export interface ImportResult {
  /** 1 when anything was rejected. */
  exitCode: number;
  /** What to print. */
  lines: string[];
  /** IDs written. */
  imported: string[];
  /** IDs refused, and why. */
  rejected: { id: string; reason: string }[];
}

/**
 * Writes translations into a locale's catalogues: only IDs the source has, only messages that
 * parse, with `state` and the `sourceHash` of the source message they were translated from.
 */
export function applyTranslations(
  project: Project,
  locale: string,
  file: ImportFile,
): ImportResult {
  const source = readSource(project);
  const targets = new Map<string, Catalogue>();
  const imported: string[] = [];
  const rejected = [...file.skipped];
  const apply = (u: ImportUnit) => {
    if (!validId(u.id)) {
      return rejected.push({ id: u.id, reason: "isn't a valid message ID" });
    }
    const src = source.ids.get(u.id);
    if (src === undefined) {
      return rejected.push({ id: u.id, reason: "isn't in the source catalogue" });
    }
    const srcEntry = src.messages.get(u.id)!;
    let cat = targets.get(src.ns);
    if (cat === undefined) {
      cat = readCatalogue(project, locale, src.ns);
      targets.set(src.ns, cat);
    }
    const existing = cat.messages.get(u.id);
    const syntax = existing === undefined ? syntaxOf(srcEntry) : syntaxOf(existing);
    const info = messageInfo(u.target, syntax);
    if (info instanceof Error) {
      return rejected.push({ id: u.id, reason: info.message });
    }
    const current = messageOf(srcEntry);
    const from = u.source ?? current;
    const e = existing === undefined ? { message: u.target } : objectOf(existing);
    e.message = u.target;
    if (syntax === "mf1") {
      e.syntax = "mf1";
    } else {
      delete e.syntax;
    }
    e.state = from === current ? u.state : "needs-review";
    e.sourceHash = sourceHash(from);
    cat.messages.set(u.id, compact(e));
    return imported.push(u.id);
  };
  for (const u of file.units) {
    apply(u);
  }
  const changed: string[] = [];
  for (const cat of targets.values()) {
    if (saveCatalogue(project, cat)) {
      changed.push(display(project, cat.path));
    }
  }
  const lines = rejected.map((r) => `${JSON.stringify(r.id)}: not imported: ${r.reason}`);
  lines.push(
    `Imported ${imported.length} translation(s) for ${locale}` +
      (rejected.length > 0 ? `, rejected ${rejected.length}` : "") +
      (changed.length > 0 ? `; wrote ${changed.join(", ")}.` : "; nothing changed."),
  );
  return { exitCode: rejected.length > 0 ? 1 : 0, lines, imported, rejected };
}

/** Runs `sync import <file>`; the format comes from the extension (`.xlf`/`.xliff`, `.po`, `.json`). */
export function syncImport(
  project: Project,
  options: { file?: string; locale?: string },
): ImportResult {
  if (options.file === undefined) {
    throw new CliError("Give the file to import: sync import <file>", 2);
  }
  const path = resolve(project.cwd, options.file);
  const size = statSync(path, { throwIfNoEntry: false })?.size;
  if (size === undefined) {
    throw new CliError(`No file at ${path}`);
  }
  if (size > MAX_XML_SIZE) {
    throw new CliError(`${path} is larger than 32 MB`);
  }
  const text = readFileSync(path, "utf8");
  const ext = extname(path).toLowerCase();
  const file =
    ext === ".xlf" || ext === ".xliff" || ext === ".xml"
      ? readXliff(text)
      : ext === ".po"
        ? readPo(text)
        : ext === ".json"
          ? readJsonTranslations(text, options.file)
          : undefined;
  if (file === undefined) {
    throw new CliError(`Can't tell ${options.file}'s format: use .xlf, .po or .json`);
  }
  if (options.locale !== undefined && file.locale !== undefined && options.locale !== file.locale) {
    throw new CliError(`${options.file} is for ${file.locale}, not ${options.locale}`);
  }
  if (file.sourceLocale !== undefined && file.sourceLocale !== project.config.sourceLocale) {
    throw new CliError(
      `${options.file} was translated from ${file.sourceLocale}, but the source locale is ${project.config.sourceLocale}`,
    );
  }
  const locale = targetLocale(project, options.locale ?? file.locale);
  return applyTranslations(project, locale, file);
}
