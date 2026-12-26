/**
 * `torso-intl pseudo`: writes pseudo-locale catalogues (`en-XA` accented and padded, `ar-XB`
 * mirrored and right-to-left) next to the source ones, for apps that don't use `compile`.
 */
import { call, engine, tooling } from "../engine.ts";
import {
  CliError,
  PSEUDO_LOCALES,
  cataloguePath,
  display,
  engineJson,
  jsonText,
  readSource,
  wouldChange,
  writeInside,
  type Entry,
  type Project,
  type PseudoStyle,
} from "./project.ts";

/** What `pseudo` did. */
export interface PseudoResult {
  /** 1 with `check` when a catalogue is stale. */
  exitCode: number;
  /** What to print. */
  lines: string[];
  /** Catalogues written (or that would be), relative to the project. */
  changed: string[];
}

/** Runs `pseudo [--style accented|rtl]` (both styles by default). */
export function pseudo(
  project: Project,
  options: { style?: string; check?: boolean } = {},
): PseudoResult {
  if (options.style !== undefined && !(options.style in PSEUDO_LOCALES)) {
    throw new CliError(`--style must be accented or rtl, not ${options.style}`, 2);
  }
  const styles = (
    options.style === undefined ? Object.keys(PSEUDO_LOCALES) : [options.style]
  ) as PseudoStyle[];
  const make = tooling("intlPseudoCatalogue");
  const source = readSource(project);
  const lines: string[] = [];
  const changed: string[] = [];
  for (const ns of [...source.catalogues.keys()].toSorted()) {
    const cat = source.catalogues.get(ns)!;
    // Messages that don't parse are left out (check reports them).
    const bad = new Set(call(() => engine().intlCheckCatalogue(engineJson(cat))).map((d) => d.id));
    for (const id of bad) {
      lines.push(`${display(project, cat.path)}:${id}: warning: doesn't parse, left out`);
    }
    const messages = new Map<string, Entry>([...cat.messages].filter(([id]) => !bad.has(id)));
    for (const style of styles) {
      const locale = PSEUDO_LOCALES[style];
      const out = JSON.parse(call(() => make(engineJson(cat, messages), style))) as {
        messages: Record<string, string>;
      };
      const ordered = Object.create(null) as Record<string, string>;
      for (const id of messages.keys()) {
        if (out.messages[id] !== undefined) {
          ordered[id] = out.messages[id];
        }
      }
      const text = jsonText({ v: 1, locale, ns, messages: ordered });
      const path = cataloguePath(project, locale, ns);
      if (options.check ? wouldChange(project, path, text) : writeInside(project, path, text)) {
        changed.push(display(project, path));
      }
    }
  }
  if (options.check) {
    lines.push(
      changed.length > 0
        ? `Pseudo catalogues are stale (${changed.join(", ")}): run torso-intl pseudo.`
        : "Pseudo catalogues are up to date.",
    );
  } else {
    lines.push(
      changed.length > 0
        ? `Wrote ${changed.join(", ")}.`
        : "Pseudo catalogues were already up to date.",
    );
  }
  return { exitCode: options.check && changed.length > 0 ? 1 : 0, lines, changed };
}
