/**
 * The project a command runs on: `torso-intl.config.json`, its catalogues, and safe paths.
 *
 * Every path comes from the config file's directory (the project root), and nothing is written
 * outside it: locales are canonical BCP 47 tags and namespaces match {@link NAMESPACE}, so neither
 * can climb out of a catalogue pattern.
 */
import { createHash } from "node:crypto";
import {
  existsSync,
  globSync,
  mkdirSync,
  readFileSync,
  realpathSync,
  writeFileSync,
} from "node:fs";
import { dirname, isAbsolute, join, matchesGlob, relative, resolve, sep } from "node:path";

import { getCanonicalLocales } from "@torso/format";

/** The config file's name, found by walking up from the working directory. */
export const CONFIG_FILE = "torso-intl.config.json";

/** What a namespace may be called: it becomes a file name. */
export const NAMESPACE = /^[A-Za-z0-9_-]{1,64}$/;

/** The pseudo-locales, by style. */
export const PSEUDO_LOCALES = { accented: "en-XA", rtl: "ar-XB" } as const;

/** A pseudo-localisation style. */
export type PseudoStyle = keyof typeof PSEUDO_LOCALES;

/** A mistake the user can fix (a bad config, a bad argument): printed without a stack. */
export class CliError extends Error {
  /** The exit code: 1, or 2 for bad usage. */
  readonly exitCode: number;

  /** An error with the message to print and the exit code to use. */
  constructor(message: string, exitCode = 1) {
    super(message);
    this.name = "CliError";
    this.exitCode = exitCode;
  }
}

/** `torso-intl.config.json`, validated, with defaults filled in. */
export interface Config {
  /** The locale the app is written in. */
  sourceLocale: string;
  /** Every locale, the source locale first. */
  locales: string[];
  /** Where catalogues live, relative to the config: `locales/{locale}/{ns}.json`. */
  catalogues: string;
  /** The source files to extract from (globs). */
  include: string[];
  /** Source files to leave out (globs). */
  exclude: string[];
  /** Where `compile` writes. */
  out: string;
  /** The namespace of IDs with no `.` in them. */
  defaultNamespace: string;
  /** Whether `compile` also writes the pseudo-locales. */
  pseudo: boolean;
}

/** A loaded project. */
export interface Project {
  /** The config file's directory: every path is relative to it. */
  root: string;
  /** The config file. */
  configPath: string;
  /** The working directory, for paths given on the command line. */
  cwd: string;
  /** The config. */
  config: Config;
}

const DEFAULTS = {
  catalogues: "locales/{locale}/{ns}.json",
  include: ["src/**/*.{ts,tsx}"],
  exclude: [] as string[],
  out: "src/locales.gen",
  defaultNamespace: "common",
  pseudo: false,
};

const KNOWN = new Set([
  "$schema",
  "sourceLocale",
  "locales",
  "catalogues",
  "include",
  "exclude",
  "out",
  "defaultNamespace",
  "pseudo",
]);

/**
 * The canonical form of a locale tag, or an error saying why it isn't one. A tag must already be
 * canonical (`en-US`, not `en-us`), because it names files.
 */
export function checkLocale(tag: unknown, what: string): string {
  if (typeof tag !== "string" || tag === "") {
    throw new CliError(`${what} must be a locale tag`);
  }
  let canonical: string | undefined;
  try {
    canonical = getCanonicalLocales(tag)[0];
  } catch {
    canonical = undefined;
  }
  if (canonical === undefined || !/^[A-Za-z0-9-]+$/.test(canonical)) {
    throw new CliError(`${what}: ${JSON.stringify(tag)} isn't a BCP 47 locale tag`);
  }
  if (canonical !== tag) {
    throw new CliError(`${what}: write ${JSON.stringify(canonical)}, not ${JSON.stringify(tag)}`);
  }
  return canonical;
}

/** A namespace name, or an error. */
export function checkNamespace(ns: unknown, what: string): string {
  if (typeof ns !== "string" || !NAMESPACE.test(ns)) {
    throw new CliError(
      `${what}: ${JSON.stringify(ns)} isn't a namespace (letters, digits, _ and -)`,
    );
  }
  return ns;
}

const stringList = (v: unknown) => Array.isArray(v) && v.every((s) => typeof s === "string" && s);

/** Validates a parsed config, listing every problem at once. */
export function validateConfig(raw: unknown, path: string): Config {
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) {
    throw new CliError(`${path}: the config must be a JSON object`);
  }
  const r = raw as Record<string, unknown>;
  const problems: string[] = [];
  const attempt = <T>(fn: () => T): T | undefined => {
    try {
      return fn();
    } catch (e) {
      problems.push(e instanceof Error ? e.message : String(e));
      return undefined;
    }
  };
  for (const key of Object.keys(r)) {
    if (!KNOWN.has(key)) {
      problems.push(`unknown setting ${JSON.stringify(key)}`);
    }
  }
  const sourceLocale = attempt(() => checkLocale(r["sourceLocale"], "sourceLocale"));
  let locales: string[] = [];
  if (!stringList(r["locales"]) || (r["locales"] as string[]).length === 0) {
    problems.push("locales must be a non-empty array of locale tags");
  } else {
    for (const [i, l] of (r["locales"] as string[]).entries()) {
      const tag = attempt(() => checkLocale(l, `locales[${i}]`));
      if (tag !== undefined && !locales.includes(tag)) {
        locales.push(tag);
      }
    }
  }
  if (sourceLocale !== undefined) {
    locales = [sourceLocale, ...locales.filter((l) => l !== sourceLocale)];
  }
  for (const pseudo of Object.values(PSEUDO_LOCALES)) {
    if (locales.includes(pseudo)) {
      problems.push(
        `locales: ${pseudo} is a pseudo-locale, written by compile --pseudo and pseudo`,
      );
    }
  }

  const catalogues = r["catalogues"] ?? DEFAULTS.catalogues;
  if (typeof catalogues !== "string") {
    problems.push("catalogues must be a path pattern");
  } else {
    const count = (s: string) => catalogues.split(s).length - 1;
    if (count("{locale}") !== 1 || count("{ns}") !== 1) {
      problems.push("catalogues must contain {locale} and {ns} once each");
    } else if (/[*?[\]]|[{}]/.test(catalogues.replace("{locale}", "").replace("{ns}", ""))) {
      problems.push("catalogues can't contain glob characters other than {locale} and {ns}");
    }
    if (!catalogues.endsWith(".json")) {
      problems.push("catalogues must end in .json");
    }
    if (isAbsolute(catalogues) || catalogues.split(/[/\\]/).includes("..")) {
      problems.push("catalogues must be a relative path inside the project");
    }
  }
  const include = r["include"] ?? DEFAULTS.include;
  if (!stringList(include)) {
    problems.push("include must be an array of globs");
  }
  const exclude = r["exclude"] ?? DEFAULTS.exclude;
  if (!stringList(exclude)) {
    problems.push("exclude must be an array of globs");
  }
  const out = r["out"] ?? DEFAULTS.out;
  if (typeof out !== "string" || out === "") {
    problems.push("out must be a directory");
  } else if (isAbsolute(out) || out.split(/[/\\]/).includes("..")) {
    problems.push("out must be a relative path inside the project");
  }
  const defaultNamespace = attempt(() =>
    checkNamespace(r["defaultNamespace"] ?? DEFAULTS.defaultNamespace, "defaultNamespace"),
  );
  const pseudo = r["pseudo"] ?? DEFAULTS.pseudo;
  if (typeof pseudo !== "boolean") {
    problems.push("pseudo must be true or false");
  }

  if (problems.length > 0) {
    throw new CliError(`${path} has problems:\n${problems.map((p) => `  - ${p}`).join("\n")}`);
  }
  return {
    sourceLocale: sourceLocale!,
    locales,
    catalogues: catalogues as string,
    include: include as string[],
    exclude: exclude as string[],
    out: out as string,
    defaultNamespace: defaultNamespace!,
    pseudo: pseudo as boolean,
  };
}

/** Finds `torso-intl.config.json` from `cwd` upwards, or reads `config`, and validates it. */
export function loadProject(options: { cwd?: string; config?: string } = {}): Project {
  const cwd = resolve(options.cwd ?? process.cwd());
  let configPath: string | undefined;
  if (options.config !== undefined) {
    configPath = resolve(cwd, options.config);
    if (!existsSync(configPath)) {
      throw new CliError(`No config at ${configPath}`);
    }
  } else {
    for (let dir = cwd; ; dir = dirname(dir)) {
      if (existsSync(join(dir, CONFIG_FILE))) {
        configPath = join(dir, CONFIG_FILE);
        break;
      }
      if (dirname(dir) === dir) {
        break;
      }
    }
    if (configPath === undefined) {
      throw new CliError(`No ${CONFIG_FILE} in ${cwd} or above it (or pass --config <path>)`);
    }
  }
  let raw: unknown;
  try {
    raw = JSON.parse(readFileSync(configPath, "utf8"));
  } catch (e) {
    throw new CliError(`${configPath} isn't valid JSON: ${(e as Error).message}`);
  }
  return { root: dirname(configPath), configPath, cwd, config: validateConfig(raw, configPath) };
}

/** A path for messages: relative to the project, with `/`. */
export function display(project: Project, path: string): string {
  return relative(project.root, path).split(sep).join("/");
}

/**
 * Resolves a project-relative path and refuses one that leaves the project (by `..` or through
 * a symbolic link).
 */
export function inside(project: Project, path: string): string {
  const abs = resolve(project.root, path);
  const rel = relative(project.root, abs);
  if (rel === "" || rel.startsWith("..") || isAbsolute(rel)) {
    throw new CliError(`Refusing to write ${abs}: it's outside the project (${project.root})`);
  }
  // The nearest existing ancestor must also be inside, once links are resolved.
  let dir = dirname(abs);
  while (!existsSync(dir)) {
    dir = dirname(dir);
  }
  const real = relative(realpathSync(project.root), realpathSync(dir));
  if (real.startsWith("..") || isAbsolute(real)) {
    throw new CliError(`Refusing to write ${abs}: it links outside the project (${project.root})`);
  }
  return abs;
}

/** Writes a file inside the project if its content differs; says whether it did. */
export function writeInside(project: Project, path: string, content: string): boolean {
  const abs = inside(project, path);
  if (existsSync(abs) && readFileSync(abs, "utf8") === content) {
    return false;
  }
  mkdirSync(dirname(abs), { recursive: true });
  writeFileSync(abs, content);
  return true;
}

/** Whether a file inside the project would change if written with `content`. */
export function wouldChange(project: Project, path: string, content: string): boolean {
  const abs = inside(project, path);
  return !existsSync(abs) || readFileSync(abs, "utf8") !== content;
}

/** A JSON file's text as the CLI writes it: 2-space indent and a trailing newline. */
export function jsonText(value: unknown): string {
  return `${JSON.stringify(value, null, 2)}\n`;
}

/** Whether an ID is valid: 1–256 characters, no control characters. */
export function validId(id: string): boolean {
  // oxlint-disable-next-line no-control-regex
  return id.length >= 1 && id.length <= 256 && !/[\p{Cc}]/u.test(id);
}

/** An ID's namespace: the part before the first `.`, else the default; `undefined` if invalid. */
export function namespaceOf(project: Project, id: string): string | undefined {
  const dot = id.indexOf(".");
  const ns = dot > 0 ? id.slice(0, dot) : project.config.defaultNamespace;
  return NAMESPACE.test(ns) ? ns : undefined;
}

/** The hash of the source message a translation was made from: SHA-256, 16 hex digits. */
export function sourceHash(message: string): string {
  return createHash("sha256").update(message, "utf8").digest("hex").slice(0, 16);
}

/** The catalogue file for a locale and namespace. */
export function cataloguePath(project: Project, locale: string, ns: string): string {
  checkNamespace(ns, "namespace");
  return resolve(
    project.root,
    project.config.catalogues.replace("{locale}", locale).replace("{ns}", ns),
  );
}

const escapeRegExp = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** The namespaces that have a catalogue file for a locale, sorted. */
export function namespacesOf(project: Project, locale: string): string[] {
  const pattern = project.config.catalogues.split(sep).join("/");
  const glob = pattern.replace("{locale}", locale).replace("{ns}", "*");
  const match = new RegExp(
    `^${escapeRegExp(pattern)
      .replace(escapeRegExp("{locale}"), escapeRegExp(locale))
      .replace(escapeRegExp("{ns}"), "([^/]+)")}$`,
  );
  const found = new Set<string>();
  for (const file of globSync(glob, { cwd: project.root })) {
    const m = match.exec(file.split(sep).join("/"));
    if (m?.[1] !== undefined && NAMESPACE.test(m[1])) {
      found.add(m[1]);
    }
  }
  return [...found].toSorted();
}

/** The source files extraction reads (absolute paths, sorted). */
export function sourceFiles(project: Project): string[] {
  const { include, exclude, out } = project.config;
  const skip = [...exclude, "**/node_modules/**", `${out.replace(/\/+$/, "")}/**`];
  const files = new Set<string>();
  for (const pattern of include) {
    for (const file of globSync(pattern, { cwd: project.root })) {
      const rel = file.split(sep).join("/");
      if (!skip.some((g) => matchesGlob(rel, g))) {
        files.add(resolve(project.root, file));
      }
    }
  }
  return [...files].toSorted();
}

// ---------------------------------------------------------------------------------------------
// Catalogues

/** A translation's state. */
export type EntryState = "new" | "translated" | "needs-review" | "final";

const STATES = new Set<string>(["new", "translated", "needs-review", "final"]);

/** A catalogue entry in object form. Unknown fields are kept as they are. */
export interface EntryObject {
  /** The message source. */
  message: string;
  /** A note for translators. */
  description?: string;
  /** `mf1` for MessageFormat 1 (default `mf2`). */
  syntax?: "mf1" | "mf2";
  /** The translation's state. */
  state?: EntryState;
  /** {@link sourceHash} of the source message this was translated from. */
  sourceHash?: string;
  /** Fields the CLI doesn't know, kept. */
  [field: string]: unknown;
}

/** A catalogue entry: a bare message, or an object. */
export type Entry = string | EntryObject;

/** One catalogue file, read for editing. */
export interface Catalogue {
  /** The absolute path. */
  path: string;
  /** The locale. */
  locale: string;
  /** The namespace. */
  ns: string;
  /** Whether the file exists. */
  exists: boolean;
  /** The file's text as read (`""` if it doesn't exist). */
  text: string;
  /** The top-level fields in file order; `messages` holds its place. */
  head: [string, unknown][];
  /** The messages, in file order. */
  messages: Map<string, Entry>;
}

/** The message source of an entry. */
export function messageOf(entry: Entry): string {
  return typeof entry === "string" ? entry : entry.message;
}

/** The syntax of an entry. */
export function syntaxOf(entry: Entry): "mf1" | "mf2" {
  return typeof entry === "object" && entry.syntax === "mf1" ? "mf1" : "mf2";
}

/** An entry in object form (a copy). */
export function objectOf(entry: Entry): EntryObject {
  return typeof entry === "string" ? { message: entry } : { ...entry };
}

/**
 * An entry written compactly: a bare string when only `message` is left, fields in a stable
 * order (message, description, syntax, state, sourceHash, then the rest as they were).
 */
export function compact(entry: EntryObject): Entry {
  // Null prototype: a field called `__proto__` is just a field.
  const out = Object.create(null) as Record<string, unknown>;
  out["message"] = entry.message;
  for (const key of ["description", "syntax", "state", "sourceHash"] as const) {
    if (entry[key] !== undefined) {
      out[key] = entry[key];
    }
  }
  for (const [key, value] of Object.entries(entry)) {
    if (!(key in out) && value !== undefined) {
      out[key] = value;
    }
  }
  return Object.keys(out).length === 1 ? entry.message : (out as EntryObject);
}

function entryProblem(value: unknown): string | undefined {
  if (typeof value === "string") {
    return undefined;
  }
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return "must be a string or { message }";
  }
  const e = value as Record<string, unknown>;
  if (typeof e["message"] !== "string") {
    return "message must be a string";
  }
  if (e["description"] !== undefined && typeof e["description"] !== "string") {
    return "description must be a string";
  }
  if (e["syntax"] !== undefined && e["syntax"] !== "mf1" && e["syntax"] !== "mf2") {
    return 'syntax must be "mf1" or "mf2"';
  }
  if (e["state"] !== undefined && !STATES.has(e["state"] as string)) {
    return "state must be new, translated, needs-review or final";
  }
  if (e["sourceHash"] !== undefined && typeof e["sourceHash"] !== "string") {
    return "sourceHash must be a string";
  }
  return undefined;
}

/** Parses a catalogue's text; throws a {@link CliError} naming the file and the problem. */
export function parseCatalogue(
  text: string,
  name: string,
): { head: [string, unknown][]; messages: Map<string, Entry> } {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (e) {
    throw new CliError(`${name}: not valid JSON: ${(e as Error).message}`);
  }
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) {
    throw new CliError(`${name}: a catalogue must be a JSON object`);
  }
  const r = raw as Record<string, unknown>;
  if (r["v"] !== undefined && r["v"] !== 1) {
    throw new CliError(
      `${name}: catalogue version ${JSON.stringify(r["v"])} isn't supported (1 is)`,
    );
  }
  const messages = new Map<string, Entry>();
  const m = r["messages"] ?? {};
  if (typeof m !== "object" || m === null || Array.isArray(m)) {
    throw new CliError(`${name}: messages must be an object`);
  }
  for (const [id, value] of Object.entries(m)) {
    const problem = validId(id)
      ? entryProblem(value)
      : "isn't a valid ID (1–256 characters, no controls)";
    if (problem !== undefined) {
      throw new CliError(`${name}: ${JSON.stringify(id)}: ${problem}`);
    }
    messages.set(id, value as Entry);
  }
  const head = Object.entries(r);
  if (!head.some(([k]) => k === "messages")) {
    head.push(["messages", undefined]);
  }
  return { head, messages };
}

/** Reads a catalogue (an empty one if the file doesn't exist). */
export function readCatalogue(project: Project, locale: string, ns: string): Catalogue {
  const path = cataloguePath(project, locale, ns);
  if (!existsSync(path)) {
    return {
      path,
      locale,
      ns,
      exists: false,
      text: "",
      head: [
        ["v", 1],
        ["locale", locale],
        ["ns", ns],
        ["messages", undefined],
      ],
      messages: new Map(),
    };
  }
  const text = readFileSync(path, "utf8");
  const name = display(project, path);
  const parsed = parseCatalogue(text, name);
  for (const [key, expected] of [
    ["locale", locale],
    ["ns", ns],
  ] as const) {
    const value = parsed.head.find(([k]) => k === key)?.[1];
    if (value !== undefined && value !== expected) {
      throw new CliError(
        `${name}: ${key} is ${JSON.stringify(value)}, but the path says ${JSON.stringify(expected)}`,
      );
    }
  }
  return { path, locale, ns, exists: true, text, ...parsed };
}

/** A catalogue's messages as a null-prototype object (so `__proto__` is just an ID). */
export function messagesObject(messages: ReadonlyMap<string, Entry>): Record<string, Entry> {
  const out = Object.create(null) as Record<string, Entry>;
  for (const [id, entry] of messages) {
    out[id] = entry;
  }
  return out;
}

/** A catalogue's text as the CLI writes it. */
export function catalogueText(cat: Catalogue): string {
  const out = Object.create(null) as Record<string, unknown>;
  for (const [key, value] of cat.head) {
    out[key] = key === "messages" ? messagesObject(cat.messages) : value;
  }
  return jsonText(out);
}

/** The JSON the engine reads for a catalogue: its current messages. */
export function engineJson(
  cat: Catalogue,
  messages: ReadonlyMap<string, Entry> = cat.messages,
): string {
  return JSON.stringify({
    v: 1,
    locale: cat.locale,
    ns: cat.ns,
    messages: messagesObject(messages),
  });
}

/** Writes a catalogue if it changed (or, with `dryRun`, only says whether it would). */
export function saveCatalogue(project: Project, cat: Catalogue, dryRun = false): boolean {
  const text = catalogueText(cat);
  return dryRun ? wouldChange(project, cat.path, text) : writeInside(project, cat.path, text);
}

/** Every source-locale catalogue, and where each ID lives. */
export interface SourceIndex {
  /** By namespace. */
  catalogues: Map<string, Catalogue>;
  /** ID to its catalogue. */
  ids: Map<string, Catalogue>;
}

/** Reads the source locale's catalogues (`extra` namespaces too, even if they have no file). */
export function readSource(project: Project, extra: Iterable<string> = []): SourceIndex {
  const locale = project.config.sourceLocale;
  const catalogues = new Map<string, Catalogue>();
  const ids = new Map<string, Catalogue>();
  for (const ns of new Set([...namespacesOf(project, locale), ...extra])) {
    const cat = readCatalogue(project, locale, ns);
    catalogues.set(ns, cat);
    for (const id of cat.messages.keys()) {
      if (!ids.has(id)) {
        ids.set(id, cat);
      }
    }
  }
  return { catalogues, ids };
}

/** The namespaces any configured locale has a catalogue for, sorted. */
export function allNamespaces(project: Project): string[] {
  const all = new Set<string>();
  for (const locale of project.config.locales) {
    for (const ns of namespacesOf(project, locale)) {
      all.add(ns);
    }
  }
  return [...all].toSorted();
}
