/**
 * `torso-intl check`: finds what's wrong with the catalogues, for each locale and namespace:
 * messages that don't parse, missing and unused IDs, arguments a translation invents, plural
 * categories a locale doesn't have or needs, and translations that need review.
 */
import { call, engine } from "../engine.ts";
import { entryInfo, errorCode, pluralProblems, type MessageInfo } from "./messages.ts";
import {
  allNamespaces,
  cataloguePath,
  display,
  engineJson,
  messageOf,
  namespaceOf,
  readCatalogue,
  sourceFiles,
  sourceHash,
  type Catalogue,
  type Entry,
  type Project,
} from "./project.ts";
import { scanProject, usedIds } from "./scan.ts";

/** One problem `check` found. */
export interface Diagnostic {
  /** Errors fail the check; warnings fail it with `strict`. */
  severity: "error" | "warning";
  /** A stable code: `syntax-error`, `missing`, `unused`, `unknown-argument`, … */
  code: string;
  /** The catalogue (relative to the project). */
  path: string;
  /** The message ID, when the problem is about one. */
  id?: string;
  /** The locale. */
  locale: string;
  /** The namespace. */
  ns: string;
  /** In English. */
  message: string;
}

/** What `check` found. */
export interface CheckResult {
  /** 1 when there are errors (or warnings, with `strict`). */
  exitCode: number;
  /** What to print. */
  lines: string[];
  /** Everything found, in catalogue order. */
  diagnostics: Diagnostic[];
}

/** How to run `check`. */
export interface CheckOptions {
  /** Fail on warnings too. */
  strict?: boolean;
  /** `text` (default) or `json`. */
  format?: "text" | "json";
}

/** Whether an entry needs review: marked so, or translated from a different source message. */
export function reviewReason(entry: Entry, source: Entry | undefined): string | undefined {
  if (typeof entry !== "object") {
    return undefined;
  }
  if (entry.state === "needs-review") {
    return "is marked needs-review";
  }
  if (
    source !== undefined &&
    entry.sourceHash !== undefined &&
    entry.sourceHash !== sourceHash(messageOf(source))
  ) {
    return "was translated from an earlier source message (stale)";
  }
  return undefined;
}

const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? "" : "s"}`;

/** Runs `check`. */
export function check(project: Project, options: CheckOptions = {}): CheckResult {
  const { sourceLocale, locales } = project.config;
  const diagnostics: Diagnostic[] = [];
  const scan = scanProject(project, sourceFiles(project));
  const used = usedIds(scan);
  const namespaces = new Set(allNamespaces(project));
  for (const id of used) {
    const ns = namespaceOf(project, id);
    if (ns !== undefined) {
      namespaces.add(ns);
    }
  }

  const read = (locale: string, ns: string): Catalogue | undefined => {
    try {
      return readCatalogue(project, locale, ns);
    } catch (e) {
      diagnostics.push({
        severity: "error",
        code: "catalogue",
        path: display(project, cataloguePath(project, locale, ns)),
        locale,
        ns,
        message: (e as Error).message,
      });
      return undefined;
    }
  };

  /** Syntax and data-model errors from the engine, by ID. */
  const engineErrors = (
    cat: Catalogue,
    report: (d: Omit<Diagnostic, "locale" | "ns" | "path">) => void,
  ) => {
    if (!cat.exists) {
      return new Set<string>();
    }
    try {
      const found = call(() => engine().intlCheckCatalogue(engineJson(cat)));
      for (const d of found) {
        report({ severity: "error", code: d.code, id: d.id, message: d.message });
      }
      return new Set(found.map((d) => d.id));
    } catch (e) {
      report({ severity: "error", code: errorCode(e as Error), message: (e as Error).message });
      return new Set<string>();
    }
  };

  // The source locale: every ID and what its message uses.
  const source = new Map<string, { entry: Entry; info?: MessageInfo; cat: Catalogue }>();
  const sortedNs = [...namespaces].toSorted();
  for (const ns of sortedNs) {
    const cat = read(sourceLocale, ns);
    if (cat === undefined) {
      continue;
    }
    const path = display(project, cat.path);
    const report = (d: Omit<Diagnostic, "locale" | "ns" | "path">) =>
      diagnostics.push({ ...d, path, locale: sourceLocale, ns });
    const bad = engineErrors(cat, report);
    for (const [id, entry] of cat.messages) {
      if (source.has(id)) {
        report({
          severity: "error",
          code: "duplicate-id",
          id,
          message: `is also in ${display(project, source.get(id)!.cat.path)}`,
        });
        continue;
      }
      const info = bad.has(id) ? undefined : entryInfo(entry);
      const ok = info instanceof Error ? undefined : info;
      if (info instanceof Error) {
        report({ severity: "error", code: errorCode(info), id, message: info.message });
      }
      source.set(id, { entry, cat, ...(ok === undefined ? {} : { info: ok }) });
      if (ok !== undefined) {
        for (const p of pluralProblems(ok, sourceLocale)) {
          report({ severity: "warning", id, ...p });
        }
      }
      if (used.size > 0 && !used.has(id)) {
        report({ severity: "warning", code: "unused", id, message: "isn't used in the code" });
      }
    }
  }
  // IDs the code uses that no source catalogue has.
  const reported = new Set<string>();
  for (const ref of [...scan.references, ...scan.definitions]) {
    if (source.has(ref.id) || reported.has(ref.id)) {
      continue;
    }
    reported.add(ref.id);
    const ns = namespaceOf(project, ref.id) ?? project.config.defaultNamespace;
    const isDefinition = scan.definitions.some((d) => d.id === ref.id);
    diagnostics.push({
      severity: "error",
      code: "missing-source",
      path: display(project, cataloguePath(project, sourceLocale, ns)),
      id: ref.id,
      locale: sourceLocale,
      ns,
      message: `is used at ${ref.file}:${ref.line}:${ref.column} but isn't in the source catalogue${isDefinition ? " (run torso-intl extract)" : ""}`,
    });
  }

  // Each target locale.
  for (const locale of locales) {
    if (locale === sourceLocale) {
      continue;
    }
    for (const ns of sortedNs) {
      const cat = read(locale, ns);
      if (cat === undefined) {
        continue;
      }
      const path = display(project, cat.path);
      const report = (d: Omit<Diagnostic, "locale" | "ns" | "path">) =>
        diagnostics.push({ ...d, path, locale, ns });
      const bad = engineErrors(cat, report);
      for (const [id, entry] of cat.messages) {
        const src = source.get(id);
        if (src === undefined) {
          report({
            severity: "warning",
            code: "not-in-source",
            id,
            message: "isn't in the source catalogue",
          });
          continue;
        }
        if (!bad.has(id)) {
          const info = entryInfo(entry);
          if (info instanceof Error) {
            report({ severity: "error", code: errorCode(info), id, message: info.message });
          } else {
            if (src.info !== undefined) {
              const known = new Set(src.info.arguments);
              const extra = info.arguments.filter((a) => !known.has(a));
              if (extra.length > 0) {
                report({
                  severity: "error",
                  code: "unknown-argument",
                  id,
                  message: `uses ${extra.map((a) => `$${a}`).join(", ")}, which the source message doesn't have`,
                });
              }
            }
            for (const p of pluralProblems(info, locale)) {
              report({ severity: "warning", id, ...p });
            }
          }
        }
        const review = reviewReason(entry, src.entry);
        if (review !== undefined) {
          report({ severity: "warning", code: "needs-review", id, message: review });
        }
      }
      for (const [id, src] of source) {
        if (src.cat.ns === ns && !cat.messages.has(id)) {
          report({
            severity: "warning",
            code: "missing",
            id,
            message: `has no ${locale} translation`,
          });
        }
      }
    }
  }

  const errors = diagnostics.filter((d) => d.severity === "error").length;
  const warnings = diagnostics.length - errors;
  const exitCode = errors > 0 || (options.strict && warnings > 0) ? 1 : 0;
  if (options.format === "json") {
    return {
      exitCode,
      lines: [JSON.stringify({ errors, warnings, diagnostics }, null, 2)],
      diagnostics,
    };
  }
  const lines: string[] = [];
  const line = (d: Diagnostic) =>
    `${d.path}${d.id === undefined ? "" : `:${d.id}`}: ${d.code}: ${d.message}`;
  for (const severity of ["error", "warning"] as const) {
    const group = diagnostics
      .map((d, i) => [d, i] as const)
      .filter(([d]) => d.severity === severity)
      .toSorted(([a, i], [b, j]) => (a.path < b.path ? -1 : a.path > b.path ? 1 : i - j));
    if (group.length === 0) {
      continue;
    }
    lines.push(severity === "error" ? "Errors:" : "Warnings:");
    for (const [d] of group) {
      lines.push(`  ${line(d)}`);
    }
  }
  lines.push(
    diagnostics.length === 0
      ? `Checked ${locales.length} locale(s) and ${sortedNs.length} namespace(s): no problems.`
      : `${plural(errors, "error")}, ${plural(warnings, "warning")}.`,
  );
  return { exitCode, lines, diagnostics };
}
