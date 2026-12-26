/**
 * `torso-intl convert`: rewrites MessageFormat 1 entries (`"syntax": "mf1"`) as MessageFormat 2,
 * and imports formatjs / react-intl message files.
 */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import { call, tooling } from "../engine.ts";
import {
  CliError,
  checkLocale,
  checkNamespace,
  compact,
  display,
  messageOf,
  namespaceOf,
  namespacesOf,
  objectOf,
  readCatalogue,
  readSource,
  saveCatalogue,
  sourceHash,
  validId,
  type Catalogue,
  type Project,
} from "./project.ts";

/** What `convert` did. */
export interface ConvertResult {
  /** 1 when an entry couldn't be converted. */
  exitCode: number;
  /** What to print. */
  lines: string[];
  /** `path:id` of each converted entry. */
  converted: string[];
  /** Entries left as they were, and why. */
  failed: { path: string; id: string; reason: string }[];
}

/** Converts one MF1 message to MF2, or says why it can't be. */
export function convertMf1(
  source: string,
): { ok: true; message: string } | { ok: false; reason: string } {
  const fn = tooling("intlConvertMf1");
  try {
    return { ok: true, message: call(() => fn(source)) };
  } catch (e) {
    if ((e as { code?: string }).code === "not-supported") {
      throw e;
    }
    return { ok: false, reason: (e as Error).message };
  }
}

/** The catalogues `convert` looks at: the given files, or every catalogue of every locale. */
function targets(project: Project, files: readonly string[]): Catalogue[] {
  const all: Catalogue[] = [];
  for (const locale of project.config.locales) {
    for (const ns of namespacesOf(project, locale)) {
      all.push(readCatalogue(project, locale, ns));
    }
  }
  if (files.length === 0) {
    return all;
  }
  return files.map((f) => {
    const path = resolve(project.cwd, f);
    const cat = all.find((c) => c.path === path);
    if (cat === undefined) {
      throw new CliError(`${f} isn't one of the project's catalogues`);
    }
    return cat;
  });
}

/**
 * Runs `convert [files…]`. Converting a source message changes its text, so translations whose
 * `sourceHash` matched the old text are moved to the new one: they aren't stale.
 */
export function convert(
  project: Project,
  options: { files?: readonly string[]; check?: boolean } = {},
): ConvertResult {
  const cats = targets(project, options.files ?? []);
  const converted: string[] = [];
  const failed: ConvertResult["failed"] = [];
  const rehash = new Map<string, { from: string; to: string }>();
  const touched = new Set<Catalogue>();
  for (const cat of cats) {
    const path = display(project, cat.path);
    for (const [id, entry] of cat.messages) {
      if (typeof entry !== "object" || entry.syntax !== "mf1") {
        continue;
      }
      const r = convertMf1(entry.message);
      if (!r.ok) {
        failed.push({ path, id, reason: r.reason });
        continue;
      }
      const e = objectOf(entry);
      e.message = r.message;
      delete e.syntax;
      cat.messages.set(id, compact(e));
      touched.add(cat);
      converted.push(`${path}:${id}`);
      if (cat.locale === project.config.sourceLocale) {
        rehash.set(id, { from: sourceHash(entry.message), to: sourceHash(r.message) });
      }
    }
  }
  if (rehash.size > 0) {
    for (const locale of project.config.locales) {
      if (locale === project.config.sourceLocale) {
        continue;
      }
      for (const ns of namespacesOf(project, locale)) {
        const cat =
          cats.find((c) => c.locale === locale && c.ns === ns) ??
          readCatalogue(project, locale, ns);
        for (const [id, entry] of cat.messages) {
          const h = rehash.get(id);
          if (h === undefined || typeof entry !== "object" || entry.sourceHash !== h.from) {
            continue;
          }
          cat.messages.set(id, compact({ ...entry, sourceHash: h.to }));
          touched.add(cat);
        }
      }
    }
  }
  const written: string[] = [];
  for (const cat of touched) {
    if (saveCatalogue(project, cat, options.check)) {
      written.push(display(project, cat.path));
    }
  }
  const lines = failed.map((f) => `${f.path}:${f.id}: can't convert: ${f.reason}`);
  lines.push(
    `Converted ${converted.length} MF1 message(s)` +
      (failed.length > 0 ? `; ${failed.length} left as they were` : "") +
      (written.length > 0
        ? `; ${options.check ? "would write" : "wrote"} ${written.join(", ")}.`
        : "."),
  );
  const stale = options.check === true && written.length > 0;
  return { exitCode: failed.length > 0 || stale ? 1 : 0, lines, converted, failed };
}

/**
 * Runs `convert --from formatjs <file> --locale <l> [--ns <ns>]`: reads a formatjs / react-intl
 * file (`{ id: "MF1" }` or `{ id: { defaultMessage | message, description } }`) into a catalogue
 * as MF2. Entries that don't convert are reported and not written.
 */
export function convertFormatjs(
  project: Project,
  options: { file?: string; locale?: string; ns?: string; check?: boolean },
): ConvertResult {
  if (options.file === undefined) {
    throw new CliError("Give the file: convert --from formatjs <file.json>", 2);
  }
  if (options.locale === undefined) {
    throw new CliError("Give the locale with --locale <locale>", 2);
  }
  const locale = checkLocale(options.locale, "--locale");
  if (!project.config.locales.includes(locale)) {
    throw new CliError(
      `${locale} isn't in the config's locales (${project.config.locales.join(", ")})`,
    );
  }
  const forced = options.ns === undefined ? undefined : checkNamespace(options.ns, "--ns");
  let raw: unknown;
  try {
    raw = JSON.parse(readFileSync(resolve(project.cwd, options.file), "utf8"));
  } catch (e) {
    throw new CliError(`${options.file}: ${(e as Error).message}`);
  }
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) {
    throw new CliError(`${options.file}: expected a JSON object of messages`);
  }
  const isSource = locale === project.config.sourceLocale;
  const source = isSource ? undefined : readSource(project);
  const cats = new Map<string, Catalogue>();
  const converted: string[] = [];
  const failed: ConvertResult["failed"] = [];
  for (const [id, value] of Object.entries(raw as Record<string, unknown>)) {
    const v = value as
      | { defaultMessage?: unknown; message?: unknown; description?: unknown }
      | string;
    const mf1 = typeof v === "string" ? v : (v?.defaultMessage ?? v?.message);
    const description =
      typeof v === "object" && typeof v?.description === "string" ? v.description : undefined;
    const ns = forced ?? source?.ids.get(id)?.ns ?? namespaceOf(project, id);
    const where = `${options.file}:${id}`;
    if (!validId(id) || ns === undefined) {
      failed.push({ path: options.file, id, reason: "isn't a valid message ID" });
      continue;
    }
    if (typeof mf1 !== "string") {
      failed.push({
        path: options.file,
        id,
        reason: "has no message (a string, defaultMessage or message)",
      });
      continue;
    }
    const r = convertMf1(mf1);
    if (!r.ok) {
      failed.push({ path: options.file, id, reason: r.reason });
      continue;
    }
    let cat = cats.get(ns);
    if (cat === undefined) {
      cat = readCatalogue(project, locale, ns);
      cats.set(ns, cat);
    }
    const existing = cat.messages.get(id);
    const e = existing === undefined ? { message: r.message } : objectOf(existing);
    e.message = r.message;
    delete e.syntax;
    if (description !== undefined && isSource) {
      e.description = description;
    }
    if (!isSource) {
      const src = source!.ids.get(id)?.messages.get(id);
      e.state = "translated";
      if (src !== undefined) {
        e.sourceHash = sourceHash(messageOf(src));
      }
    }
    cat.messages.set(id, compact(e));
    converted.push(where);
  }
  const written: string[] = [];
  for (const cat of cats.values()) {
    if (saveCatalogue(project, cat, options.check)) {
      written.push(display(project, cat.path));
    }
  }
  const lines = failed.map((f) => `${f.path}:${f.id}: can't convert: ${f.reason}`);
  lines.push(
    `Imported ${converted.length} formatjs message(s) as MF2` +
      (failed.length > 0 ? `; skipped ${failed.length}` : "") +
      (written.length > 0
        ? `; ${options.check ? "would write" : "wrote"} ${written.join(", ")}.`
        : "."),
  );
  return { exitCode: failed.length > 0 ? 1 : 0, lines, converted, failed };
}
