/**
 * `torso-intl extract`: reads message references from the code and writes the messages that
 * `defineMessages` declares into the source locale's catalogues. Nothing is ever deleted: unused
 * entries are reported by `check`.
 */
import {
  display,
  namespaceOf,
  objectOf,
  compact,
  readCatalogue,
  readSource,
  saveCatalogue,
  sourceFiles,
  validId,
  type Catalogue,
  type Entry,
  type Project,
} from "./project.ts";
import { scanProject, type ScanResult } from "./scan.ts";

/** What `extract` did, or would do with `check`. */
export interface ExtractResult {
  /** The exit code: 1 with `check` when catalogues would change. */
  exitCode: number;
  /** What to print. */
  lines: string[];
  /** IDs added to the source catalogues. */
  added: string[];
  /** IDs whose message or description changed. */
  updated: string[];
  /** Catalogues written (or that would be), relative to the project. */
  changed: string[];
  /** What the code scan found. */
  scan: ScanResult;
}

/** Runs `extract`. With `check`, writes nothing. */
export function extract(project: Project, options: { check?: boolean } = {}): ExtractResult {
  const scan = scanProject(project, sourceFiles(project));
  const lines = scan.warnings.map((w) => `${w.file}:${w.line}:${w.column}: warning: ${w.message}`);
  const source = readSource(project);
  const touched = new Map<string, Catalogue>();
  const added: string[] = [];
  const updated: string[] = [];
  const seen = new Map<string, { message: string; where: string }>();

  for (const def of scan.definitions) {
    const where = `${def.file}:${def.line}:${def.column}`;
    const first = seen.get(def.id);
    if (first !== undefined) {
      if (first.message !== def.message) {
        lines.push(
          `${where}: warning: ${JSON.stringify(def.id)} is also defined at ${first.where} with a different message; the first is used`,
        );
      }
      continue;
    }
    seen.set(def.id, { message: def.message, where });
    if (!validId(def.id)) {
      lines.push(`${where}: warning: ${JSON.stringify(def.id)} isn't a valid message ID`);
      continue;
    }
    let cat = source.ids.get(def.id);
    if (cat === undefined) {
      const ns = namespaceOf(project, def.id);
      if (ns === undefined) {
        lines.push(`${where}: warning: ${JSON.stringify(def.id)}'s namespace isn't a valid name`);
        continue;
      }
      cat = source.catalogues.get(ns) ?? readCatalogue(project, project.config.sourceLocale, ns);
      source.catalogues.set(ns, cat);
    }
    const existing = cat.messages.get(def.id);
    let next: Entry;
    if (existing === undefined) {
      next = compact({ message: def.message, description: def.description });
      added.push(def.id);
    } else {
      const e = objectOf(existing);
      if (e.message !== def.message) {
        e.message = def.message;
        // Code declares MessageFormat 2.
        delete e.syntax;
      }
      if (def.description !== undefined) {
        e.description = def.description;
      }
      next = compact(e);
      if (JSON.stringify(next) === JSON.stringify(existing)) {
        continue;
      }
      updated.push(def.id);
    }
    cat.messages.set(def.id, next);
    touched.set(cat.path, cat);
  }

  const changed: string[] = [];
  for (const cat of [...touched.values()].toSorted((a, b) => a.path.localeCompare(b.path))) {
    if (saveCatalogue(project, cat, options.check)) {
      changed.push(display(project, cat.path));
    }
  }

  const refs = scan.references.length;
  lines.push(
    `Read ${scan.files} file(s): ${refs} reference(s), ${scan.definitions.length} definition(s).`,
  );
  if (options.check) {
    if (changed.length > 0) {
      lines.push(
        `The source catalogues are out of date (${changed.join(", ")}): run torso-intl extract.`,
      );
    } else {
      lines.push("The source catalogues are up to date.");
    }
  } else if (changed.length > 0) {
    lines.push(`Added ${added.length}, updated ${updated.length}, in ${changed.join(", ")}.`);
  } else {
    lines.push("The source catalogues were already up to date.");
  }
  return {
    exitCode: options.check && changed.length > 0 ? 1 : 0,
    lines,
    added,
    updated,
    changed,
    scan,
  };
}
