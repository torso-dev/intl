/**
 * A small, safe XML reader and escaping, for XLIFF. It reads elements, attributes, text, CDATA,
 * comments and processing instructions, and refuses document type declarations, so there's no
 * entity expansion beyond the five predefined entities and character references.
 */

/** The largest document read, in UTF-16 code units (about 32 MB of ASCII). */
export const MAX_XML_SIZE = 32 * 1024 * 1024;

const MAX_DEPTH = 256;

/** An element. Names keep their prefix; {@link localName} strips it. */
export interface XmlElement {
  /** The qualified name (`xliff`, `xml:space`'s owner…). */
  name: string;
  /** Attributes by qualified name. */
  attributes: Map<string, string>;
  /** Child elements and text, in order. */
  children: (XmlElement | string)[];
}

/** A malformed or refused document. */
export class XmlError extends Error {
  /** An error with the offending position. */
  constructor(message: string, offset?: number, text?: string) {
    super(
      offset === undefined || text === undefined
        ? message
        : `${message} (line ${text.slice(0, offset).split("\n").length})`,
    );
    this.name = "XmlError";
  }
}

/** A name without its namespace prefix. */
export function localName(name: string): string {
  const colon = name.indexOf(":");
  return colon === -1 ? name : name.slice(colon + 1);
}

/** Child elements with a local name. */
export function childElements(el: XmlElement, name?: string): XmlElement[] {
  return el.children.filter(
    (c): c is XmlElement =>
      typeof c !== "string" && (name === undefined || localName(c.name) === name),
  );
}

/** An element's text content (its children must all be text). */
export function textOf(el: XmlElement): string {
  let out = "";
  for (const c of el.children) {
    if (typeof c !== "string") {
      throw new XmlError(
        `<${el.name}> has a <${c.name}> element inside, but only text is supported`,
      );
    }
    out += c;
  }
  return out;
}

const NAME = /[A-Za-z_:À-￿][\w.:·À-￿-]*/y;

function validChar(cp: number): boolean {
  return (
    cp === 0x9 ||
    cp === 0xa ||
    cp === 0xd ||
    (cp >= 0x20 && cp <= 0xd7ff) ||
    (cp >= 0xe000 && cp <= 0xfffd) ||
    (cp >= 0x10000 && cp <= 0x10ffff)
  );
}

const PREDEFINED: Record<string, string> = { lt: "<", gt: ">", amp: "&", quot: '"', apos: "'" };

/** Parses an XML document into its root element. */
export function parseXml(input: string): XmlElement {
  if (input.length > MAX_XML_SIZE) {
    throw new XmlError(`The document is larger than ${MAX_XML_SIZE / 1024 / 1024} MB`);
  }
  // End-of-line handling (XML 1.0 §2.11).
  const text = input.replace(/^﻿/, "").replace(/\r\n?/g, "\n");
  for (const ch of text) {
    const cp = ch.codePointAt(0)!;
    if (!validChar(cp)) {
      throw new XmlError(
        `U+${cp.toString(16).toUpperCase().padStart(4, "0")} isn't allowed in XML`,
      );
    }
  }
  let pos = 0;
  const fail = (message: string): never => {
    throw new XmlError(message, pos, text);
  };
  const name = (): string => {
    NAME.lastIndex = pos;
    const m = NAME.exec(text);
    if (m === null) {
      fail("Expected a name");
    }
    pos += m![0].length;
    return m![0];
  };
  const space = () => {
    while (pos < text.length && /\s/.test(text[pos]!)) {
      pos++;
    }
  };
  const decode = (raw: string): string =>
    raw.replace(/&([^;&]*);|&/g, (whole, ref: string | undefined) => {
      if (ref === undefined) {
        fail("A bare & must be written &amp;");
      }
      const known = PREDEFINED[ref!];
      if (known !== undefined) {
        return known;
      }
      const m = /^#(?:x([0-9A-Fa-f]{1,6})|([0-9]{1,7}))$/.exec(ref!);
      if (m === null) {
        return fail(
          `Unknown entity &${ref};: only &lt; &gt; &amp; &quot; &apos; and character references are allowed`,
        );
      }
      const cp = m[1] !== undefined ? parseInt(m[1], 16) : parseInt(m[2]!, 10);
      if (!validChar(cp)) {
        fail(`${whole} isn't a character XML allows`);
      }
      return String.fromCodePoint(cp);
    });
  /** Skips comments, PIs and the declaration; refuses DOCTYPE and other declarations. */
  const misc = (): boolean => {
    if (text.startsWith("<!--", pos)) {
      const end = text.indexOf("-->", pos + 4);
      if (end === -1) {
        fail("Unclosed comment");
      }
      pos = end + 3;
      return true;
    }
    if (text.startsWith("<?", pos)) {
      const end = text.indexOf("?>", pos + 2);
      if (end === -1) {
        fail("Unclosed processing instruction");
      }
      pos = end + 2;
      return true;
    }
    if (text.startsWith("<!DOCTYPE", pos) || text.startsWith("<!ENTITY", pos)) {
      fail("Document type declarations (<!DOCTYPE>, <!ENTITY>) aren't allowed");
    }
    if (text.startsWith("<!", pos) && !text.startsWith("<![CDATA[", pos)) {
      fail("Declarations aren't allowed");
    }
    return false;
  };

  const element = (depth: number): XmlElement => {
    if (depth > MAX_DEPTH) {
      fail("Elements are nested too deeply");
    }
    pos++; // <
    const el: XmlElement = { name: name(), attributes: new Map(), children: [] };
    for (;;) {
      space();
      if (text.startsWith("/>", pos)) {
        pos += 2;
        return el;
      }
      if (text[pos] === ">") {
        pos++;
        break;
      }
      const attr = name();
      space();
      if (text[pos] !== "=") {
        fail(`Expected = after ${attr}`);
      }
      pos++;
      space();
      const quote = text[pos];
      if (quote !== '"' && quote !== "'") {
        fail(`Expected a quoted value for ${attr}`);
      }
      const end = text.indexOf(quote!, pos + 1);
      if (end === -1) {
        fail(`Unclosed value for ${attr}`);
      }
      const raw = text.slice(pos + 1, end);
      if (raw.includes("<")) {
        fail(`< isn't allowed in ${attr}'s value`);
      }
      if (el.attributes.has(attr)) {
        fail(`${attr} appears twice`);
      }
      // Attribute-value normalisation: literal whitespace becomes spaces, references don't.
      el.attributes.set(attr, decode(raw.replace(/[\t\n]/g, " ")));
      pos = end + 1;
    }
    let buffer = "";
    const flush = () => {
      if (buffer !== "") {
        el.children.push(buffer);
      }
      buffer = "";
    };
    for (;;) {
      if (pos >= text.length) {
        fail(`<${el.name}> isn't closed`);
      }
      if (text.startsWith("<![CDATA[", pos)) {
        const end = text.indexOf("]]>", pos + 9);
        if (end === -1) {
          fail("Unclosed CDATA section");
        }
        buffer += text.slice(pos + 9, end);
        pos = end + 3;
      } else if (text.startsWith("</", pos)) {
        pos += 2;
        const close = name();
        if (close !== el.name) {
          fail(`</${close}> closes <${el.name}>`);
        }
        space();
        if (text[pos] !== ">") {
          fail("Expected >");
        }
        pos++;
        flush();
        return el;
      } else if (text[pos] === "<") {
        if (misc()) {
          continue;
        }
        flush();
        el.children.push(element(depth + 1));
      } else {
        const next = text.indexOf("<", pos);
        const end = next === -1 ? text.length : next;
        const raw = text.slice(pos, end);
        if (raw.includes("]]>")) {
          fail("]]> isn't allowed in text");
        }
        buffer += decode(raw);
        pos = end;
      }
    }
  };

  let root: XmlElement | undefined;
  for (;;) {
    space();
    if (pos >= text.length) {
      break;
    }
    if (misc()) {
      continue;
    }
    if (text[pos] !== "<" || root !== undefined) {
      fail("Expected one root element");
    }
    root = element(0);
  }
  if (root === undefined) {
    throw new XmlError("The document has no root element");
  }
  return root;
}

/** Escapes text content. */
export function escapeText(s: string): string {
  checkXmlChars(s);
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/\r/g, "&#13;");
}

/** Escapes an attribute value (double-quoted). */
export function escapeAttribute(s: string): string {
  return escapeText(s)
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&apos;")
    .replace(/\n/g, "&#10;")
    .replace(/\t/g, "&#9;");
}

function checkXmlChars(s: string): void {
  for (const ch of s) {
    const cp = ch.codePointAt(0)!;
    if (!validChar(cp)) {
      throw new XmlError(
        `U+${cp.toString(16).toUpperCase().padStart(4, "0")} can't be written in XML 1.0`,
      );
    }
  }
}
