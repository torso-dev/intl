/**
 * Finds message references in TypeScript and TSX with oxc-parser: `t("id")`, `x.t("id")`,
 * `x.format("id")`, `<T id="id">`, and `defineMessages({ id: { message, description } })`.
 */
import { readFileSync } from "node:fs";

import { parseSync } from "oxc-parser";

import { display, type Project } from "./project.ts";

/** Where something is in a source file (1-based line and column). */
export interface Location {
  /** The file, relative to the project. */
  file: string;
  /** 1-based. */
  line: number;
  /** 1-based. */
  column: number;
}

/** A message ID used in code. */
export interface Reference extends Location {
  /** The message ID. */
  id: string;
}

/** A message declared in code with `defineMessages`. */
export interface Definition extends Reference {
  /** The source message. */
  message: string;
  /** The note for translators. */
  description?: string;
}

/** Something extraction couldn't read, such as an ID that isn't a literal. */
export interface ScanWarning extends Location {
  /** What went wrong. */
  message: string;
}

/** What a scan found. */
export interface ScanResult {
  /** IDs used in `t()`, `.t()`, `.format()` and `<T id>`. */
  references: Reference[];
  /** Messages from `defineMessages`. */
  definitions: Definition[];
  /** Problems, with where they are. */
  warnings: ScanWarning[];
  /**
   * `t(messages.items)` where `messages` isn't from `defineMessages` in the same file: an ID if
   * some file defines it (see {@link scanProject}), else a warning.
   */
  candidates: Reference[];
  /** How many files were read. */
  files: number;
}

interface Node {
  type: string;
  start: number;
  end: number;
  [key: string]: unknown;
}

const isNode = (v: unknown): v is Node =>
  typeof v === "object" && v !== null && typeof (v as Node).type === "string";

function walk(node: Node, visit: (n: Node) => void): void {
  visit(node);
  for (const key of Object.keys(node)) {
    const v = node[key];
    if (Array.isArray(v)) {
      for (const c of v) {
        if (isNode(c)) {
          walk(c, visit);
        }
      }
    } else if (isNode(v)) {
      walk(v, visit);
    }
  }
}

/** Strips parentheses and `as`/`satisfies`/`!` wrappers. */
function unwrap(node: Node): Node {
  let n = node;
  while (
    n.type === "ParenthesizedExpression" ||
    n.type === "TSAsExpression" ||
    n.type === "TSSatisfiesExpression" ||
    n.type === "TSNonNullExpression"
  ) {
    n = n["expression"] as Node;
  }
  return n;
}

/** A string literal's value, or a template literal's with no substitutions. */
function literal(node: unknown): string | undefined {
  if (!isNode(node)) {
    return undefined;
  }
  const n = unwrap(node);
  if (n.type === "Literal" && typeof n["value"] === "string") {
    return n["value"];
  }
  if (n.type === "TemplateLiteral" && (n["expressions"] as unknown[]).length === 0) {
    const cooked = ((n["quasis"] as Node[])[0]?.["value"] as { cooked?: string | null })?.cooked;
    return typeof cooked === "string" ? cooked : undefined;
  }
  return undefined;
}

/** The name a callee ends in: `t` for `t(…)` and `intl.t(…)`; member calls are flagged. */
function calleeName(callee: Node): { name: string; member: boolean } | undefined {
  const c = unwrap(callee);
  if (c.type === "Identifier") {
    return { name: c["name"] as string, member: false };
  }
  if (c.type === "MemberExpression" && !c["computed"]) {
    const p = c["property"] as Node;
    if (p.type === "Identifier") {
      return { name: p["name"] as string, member: true };
    }
  }
  return undefined;
}

function propertyKey(prop: Node): string | undefined {
  const key = prop["key"] as Node;
  if (!prop["computed"] && key.type === "Identifier") {
    return key["name"] as string;
  }
  return literal(key);
}

/** Scans one file's text. `file` is the name used in locations. */
export function scanSource(text: string, file: string): ScanResult {
  const result: ScanResult = {
    references: [],
    definitions: [],
    warnings: [],
    candidates: [],
    files: 1,
  };
  const lineStarts = [0];
  for (let i = 0; i < text.length; i++) {
    if (text.charCodeAt(i) === 10) {
      lineStarts.push(i + 1);
    }
  }
  const at = (offset: number): Location => {
    let lo = 0;
    let hi = lineStarts.length - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (lineStarts[mid]! <= offset) {
        lo = mid;
      } else {
        hi = mid - 1;
      }
    }
    return { file, line: lo + 1, column: offset - lineStarts[lo]! + 1 };
  };
  const warn = (node: Node, message: string) =>
    result.warnings.push({ ...at(node.start), message });

  const parsed = parseSync(file, text);
  for (const e of parsed.errors) {
    const offset = e.labels[0]?.start ?? 0;
    result.warnings.push({ ...at(offset), message: `couldn't parse: ${e.message}` });
  }
  const program = parsed.program as unknown as Node;

  // `const messages = defineMessages({...})`: `t(messages.items)` then refers to `items`.
  const defined = new Map<string, Set<string>>();
  const calls: { arg: Node; call: Node }[] = [];
  const bound = new Set<Node>();
  const unbound: Node[] = [];

  const define = (call: Node) => {
    const arg = (call["arguments"] as Node[])[0];
    const ids = new Set<string>();
    const obj = arg === undefined ? undefined : unwrap(arg);
    if (obj?.type !== "ObjectExpression") {
      warn(call, "defineMessages needs an object literal");
      return ids;
    }
    for (const prop of obj["properties"] as Node[]) {
      if (prop.type !== "Property") {
        warn(prop, "defineMessages: spread properties can't be extracted");
        continue;
      }
      const id = propertyKey(prop);
      if (id === undefined) {
        warn(prop, "defineMessages: the ID must be an identifier or a string literal");
        continue;
      }
      ids.add(id);
      const value = unwrap(prop["value"] as Node);
      if (value.type !== "ObjectExpression") {
        warn(value, `defineMessages: ${JSON.stringify(id)} must be { message, description? }`);
        continue;
      }
      let message: string | undefined;
      let description: string | undefined;
      let ok = true;
      for (const field of value["properties"] as Node[]) {
        if (field.type !== "Property") {
          continue;
        }
        const name = propertyKey(field);
        if (name !== "message" && name !== "description") {
          continue;
        }
        const v = literal(field["value"]);
        if (v === undefined) {
          warn(field, `defineMessages: ${JSON.stringify(id)}'s ${name} isn't a string literal`);
          ok = false;
        } else if (name === "message") {
          message = v;
        } else {
          description = v;
        }
      }
      if (!ok) {
        continue;
      }
      if (message === undefined) {
        warn(value, `defineMessages: ${JSON.stringify(id)} has no message`);
        continue;
      }
      result.definitions.push({
        id,
        ...at(prop.start),
        message,
        ...(description === undefined ? {} : { description }),
      });
    }
    return ids;
  };

  walk(program, (n) => {
    if (n.type === "VariableDeclarator") {
      const init = n["init"];
      const id = n["id"] as Node;
      if (isNode(init) && id.type === "Identifier") {
        const call = unwrap(init);
        if (
          call.type === "CallExpression" &&
          calleeName(call["callee"] as Node)?.name === "defineMessages"
        ) {
          bound.add(call);
          defined.set(id["name"] as string, define(call));
        }
      }
    } else if (n.type === "CallExpression") {
      const callee = calleeName(n["callee"] as Node);
      if (callee === undefined) {
        return;
      }
      if (callee.name === "defineMessages") {
        // Bound to a variable: handled by its declarator, which is visited first.
        if (!bound.has(n)) {
          unbound.push(n);
        }
        return;
      }
      const isT = callee.name === "t";
      const isFormat = callee.name === "format" && callee.member;
      const arg = (n["arguments"] as Node[])[0];
      if ((!isT && !isFormat) || arg === undefined || arg.type === "SpreadElement") {
        return;
      }
      calls.push({ arg, call: n });
    } else if (n.type === "JSXOpeningElement") {
      const name = n["name"] as Node;
      const isT =
        (name.type === "JSXIdentifier" && name["name"] === "T") ||
        (name.type === "JSXMemberExpression" && (name["property"] as Node)["name"] === "T");
      if (!isT) {
        return;
      }
      for (const attr of n["attributes"] as Node[]) {
        if (attr.type !== "JSXAttribute" || (attr["name"] as Node)["name"] !== "id") {
          continue;
        }
        const value = attr["value"] as Node | null;
        const id =
          value === null
            ? undefined
            : value.type === "JSXExpressionContainer"
              ? literal(value["expression"])
              : literal(value);
        if (id === undefined) {
          warn(attr, "<T id> isn't a string literal, so it can't be extracted");
        } else {
          result.references.push({ id, ...at(attr.start) });
        }
      }
    }
  });

  // defineMessages calls not bound to a variable (`export default defineMessages({...})`).
  for (const call of unbound) {
    define(call);
  }

  for (const { arg, call } of calls) {
    const id = literal(arg);
    if (id !== undefined) {
      result.references.push({ id, ...at(arg.start) });
      continue;
    }
    const a = unwrap(arg);
    // `t(messages.items)`, where `messages` came from defineMessages here or in another file.
    if (a.type === "MemberExpression") {
      const object = unwrap(a["object"] as Node);
      const ids = object.type === "Identifier" ? defined.get(object["name"] as string) : undefined;
      const property = a["property"] as Node;
      const key = a["computed"]
        ? literal(property)
        : property.type === "Identifier"
          ? (property["name"] as string)
          : undefined;
      if (key !== undefined && ids?.has(key)) {
        result.references.push({ id: key, ...at(arg.start) });
        continue;
      }
      if (
        key !== undefined &&
        ids === undefined &&
        calleeName(call["callee"] as Node)?.name === "t"
      ) {
        result.candidates.push({ id: key, ...at(arg.start) });
        continue;
      }
    }
    // `.format(x)` is too common outside Intl (dates, numbers) to warn about.
    if (calleeName(call["callee"] as Node)?.name === "t") {
      warn(arg, "the message ID isn't a string literal, so it can't be extracted");
    }
  }
  result.warnings.sort((a, b) => a.line - b.line || a.column - b.column);
  return result;
}

/**
 * Scans every source file the config includes. Candidates (`t(messages.items)` across files)
 * become references when a file defines the ID, and warnings otherwise.
 */
export function scanProject(project: Project, files: readonly string[]): ScanResult {
  const all: ScanResult = {
    references: [],
    definitions: [],
    warnings: [],
    candidates: [],
    files: 0,
  };
  for (const path of files) {
    const r = scanSource(readFileSync(path, "utf8"), display(project, path));
    all.references.push(...r.references);
    all.definitions.push(...r.definitions);
    all.warnings.push(...r.warnings);
    all.candidates.push(...r.candidates);
    all.files++;
  }
  const defined = new Set(all.definitions.map((d) => d.id));
  for (const c of all.candidates) {
    if (defined.has(c.id)) {
      all.references.push(c);
    } else {
      all.warnings.push({
        file: c.file,
        line: c.line,
        column: c.column,
        message: "the message ID isn't a string literal, so it can't be extracted",
      });
    }
  }
  all.candidates = [];
  all.warnings.sort((a, b) =>
    a.file < b.file ? -1 : a.file > b.file ? 1 : a.line - b.line || a.column - b.column,
  );
  return all;
}

/** Every ID the code uses or defines, for `check` and `compile`. */
export function usedIds(scan: ScanResult): Set<string> {
  return new Set([...scan.references.map((r) => r.id), ...scan.definitions.map((d) => d.id)]);
}
