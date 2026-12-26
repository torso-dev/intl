/**
 * `createIntl`: negotiate a locale, load its catalogues lazily, format messages.
 */
import { init } from "@torso/format";

import { call, engine, toArguments } from "./engine";
import { IntlError, type MessageError } from "./errors";
import type {
  CatalogueData,
  FormattedMessage,
  Manifest,
  MessageId,
  MessagePart,
  MessageValues,
  ValuesOf,
} from "./types";

type Bundle = InstanceType<ReturnType<typeof engine>["IntlBundle"]>;
type EnginePart = ReturnType<Bundle["format"]>["parts"][number];
type EngineFormatted = ReturnType<Bundle["format"]>;

/** How an `Intl` is made. */
export interface IntlOptions {
  /** Every locale and its catalogues' loaders, from `torso-intl compile`. */
  manifest?: Manifest;
  /** Catalogues to start with, for apps that bundle them or load them their own way. */
  catalogues?: readonly CatalogueData[];
  /**
   * What the user asked for, best first: `navigator.languages`, a saved choice, the
   * `Accept-Language` header's tags. Defaults to the manifest's source locale.
   */
  locales?: string | readonly string[];
  /** Namespaces to load before `createIntl` resolves (default: `["common"]` where it exists). */
  namespaces?: readonly string[];
  /**
   * Wrap placeholders in Unicode bidi isolates in `t()`'s strings (default `true`), as the
   * MessageFormat 2 spec requires for plain text. Turn off only where the UI isolates values
   * itself.
   */
  bidi?: boolean;
  /** Called for every formatting problem (a missing message, a bad argument). */
  onError?: (error: MessageError) => void;
  /** Throw an `IntlError` (`strict`) on any formatting problem instead. For tests. */
  strict?: boolean;
}

function list(locales: string | readonly string[] | undefined): string[] {
  if (locales === undefined) {
    return [];
  }
  return typeof locales === "string" ? [locales] : [...locales];
}

function part(p: EnginePart): MessagePart {
  const out: MessagePart = { type: p.kind as MessagePart["type"], value: p.value };
  if (p.name !== undefined) {
    out.name = p.name;
  }
  if (p.markup !== undefined) {
    out.kind = p.markup as MessagePart["kind"];
  }
  if (p.options.length > 0) {
    const options: Record<string, string> = Object.create(null);
    for (const o of p.options) {
      options[o.name] = o.value;
    }
    out.options = Object.freeze(options);
  }
  if (p.dir !== undefined) {
    out.dir = p.dir as MessagePart["dir"];
  }
  if (p.isolate) {
    out.isolate = true;
  }
  if (p.id !== undefined) {
    out.id = p.id;
  }
  return out;
}

function formatted(f: EngineFormatted, id: string | undefined): FormattedMessage {
  const locale = f.locale;
  return {
    text: f.text,
    parts: f.parts.map(part),
    dir: f.dir === "rtl" ? "rtl" : "ltr",
    ...(locale === undefined ? {} : { locale }),
    errors: f.errors.map((e) => ({
      code: e.code,
      message: e.message,
      ...(id === undefined ? {} : { id }),
      ...(locale === undefined ? {} : { locale }),
    })),
  };
}

async function loaded(
  loader: () => Promise<{ default: CatalogueData } | CatalogueData>,
): Promise<CatalogueData> {
  const m = await loader();
  return "default" in m && typeof m.default === "object" ? m.default : (m as CatalogueData);
}

/**
 * Translated messages for one locale (with its fallbacks), from catalogues. Make one with
 * {@link createIntl}; switch language with {@link Intl.withLocale}, which makes another.
 */
export class Intl {
  readonly #bundle: Bundle;
  readonly #options: IntlOptions;
  readonly #loaded = new Set<string>();
  /** Every namespace asked for, loaded or not (a locale may have no catalogue for one). */
  readonly #namespaces = new Set<string>();

  /** The negotiated locale: what the UI is in. */
  readonly locale: string;
  /** Where messages are looked up, in order: the locale, its CLDR parents, the source locale. */
  readonly locales: readonly string[];
  /** The UI's direction: put it on the root element (`<html dir>`). */
  readonly dir: "ltr" | "rtl";

  /** @internal Use {@link createIntl}. */
  constructor(bundle: Bundle, locale: string, options: IntlOptions) {
    this.#bundle = bundle;
    this.#options = options;
    this.locale = locale;
    this.locales = Object.freeze(bundle.locales());
    this.dir = bundle.dir() === "rtl" ? "rtl" : "ltr";
  }

  #report(f: FormattedMessage): FormattedMessage {
    if (f.errors.length === 0) {
      return f;
    }
    if (this.#options.strict) {
      const first = f.errors[0]!;
      throw new IntlError("strict", `${first.id ?? "message"}: ${first.message} (${first.code})`);
    }
    for (const e of f.errors) {
      this.#options.onError?.(e);
    }
    return f;
  }

  /** Formats a message as a string. A missing message formats as `{id}` and is reported. */
  t<K extends MessageId>(id: K, values?: ValuesOf<K>): string {
    return this.format(id, values).text;
  }

  /** Formats a message, keeping its parts, direction and source locale. */
  format<K extends MessageId>(id: K, values?: ValuesOf<K>): FormattedMessage {
    const args = toArguments(values as MessageValues | undefined);
    const bidi = this.#options.bidi !== false;
    return this.#report(
      formatted(
        call(() => this.#bundle.format(id, args, bidi)),
        id,
      ),
    );
  }

  /** Whether any locale in the chain has the message. */
  has(id: string): boolean {
    return this.#bundle.has(id);
  }

  /** Adds a catalogue for one of {@link locales}. Its messages win over earlier ones. */
  add(catalogue: CatalogueData): void {
    call(() => this.#bundle.add(JSON.stringify(catalogue)));
    if (catalogue.ns !== undefined) {
      this.#loaded.add(`${catalogue.locale}/${catalogue.ns}`);
    }
  }

  /**
   * Loads namespaces for every locale in the chain that the manifest has. Already loaded ones
   * are skipped, so call it freely (on route change, say).
   */
  async load(...namespaces: string[]): Promise<void> {
    for (const ns of namespaces) {
      this.#namespaces.add(ns);
    }
    const manifest = this.#options.manifest;
    if (!manifest) {
      return;
    }
    const jobs: Promise<void>[] = [];
    // Least specific first, so more specific catalogues are added last and win.
    for (let i = this.locales.length - 1; i >= 0; i--) {
      const locale = this.locales[i]!;
      const entry = manifest.locales[locale];
      if (!entry) {
        continue;
      }
      for (const ns of namespaces) {
        const key = `${locale}/${ns}`;
        const loader = entry.namespaces[ns];
        if (!loader || this.#loaded.has(key)) {
          continue;
        }
        this.#loaded.add(key);
        jobs.push(
          loaded(loader).then(
            (cat) => this.add(cat),
            (e: unknown) => {
              this.#loaded.delete(key);
              throw new IntlError("catalogue", `Torso Intl: couldn't load ${key}`, { cause: e });
            },
          ),
        );
      }
    }
    await Promise.all(jobs);
  }

  /** Namespaces loaded so far, for each locale. */
  loadedNamespaces(): string[] {
    return [...this.#loaded];
  }

  /**
   * An `Intl` for other locales, with the same options (the manifest and the catalogues given to
   * `createIntl`) and the namespaces loaded here. The original keeps working, so a UI can switch
   * when the new one is ready.
   */
  async withLocale(locales: string | readonly string[]): Promise<Intl> {
    const namespaces = [
      ...new Set([
        ...this.#namespaces,
        ...[...this.#loaded].map((k) => k.slice(k.indexOf("/") + 1)),
      ]),
    ];
    return createIntl({ ...this.#options, locales, namespaces });
  }
}

/** The best of `available` for `requested` (best first), by CLDR fallback and likely scripts. */
export function negotiate(
  requested: string | readonly string[],
  available: readonly string[],
): string | undefined {
  return call(() => engine().intlNegotiate(list(requested), [...available]));
}

/** `ltr` or `rtl`, from the locale's script (`ar`, `he`, `fa`, `ur` are `rtl`). */
export function direction(locale: string): "ltr" | "rtl" {
  return call(() => engine().intlDirection(locale)) === "rtl" ? "rtl" : "ltr";
}

/** The CLDR fallback chain for a locale: `en-AU` → `["en-AU", "en-001", "en"]`. */
export function fallbackChain(locale: string): string[] {
  return call(() => engine().intlFallbackChain(locale));
}

/**
 * Negotiates a locale from the manifest (and `catalogues`), loads its namespaces and resolves
 * when messages are ready. On the web this waits for Format's engine (`init()`) first.
 */
export async function createIntl(options: IntlOptions = {}): Promise<Intl> {
  await init();
  const manifest = options.manifest;
  const catalogues = options.catalogues ?? [];
  const available = [
    ...new Set([...Object.keys(manifest?.locales ?? {}), ...catalogues.map((c) => c.locale)]),
  ];
  const source = manifest?.source ?? catalogues[0]?.locale;
  if (source === undefined) {
    throw new IntlError("locale", "Torso Intl: give a manifest or at least one catalogue");
  }
  const requested = list(options.locales);
  const locale = negotiate([...requested, source], available) ?? source;
  // The negotiated locale, then the source locale as the last resort.
  const bundle = call(
    () => new (engine().IntlBundle)(locale === source ? [locale] : [locale, source]),
  );
  const intl = new Intl(bundle, locale, options);
  for (const c of catalogues) {
    if (intl.locales.includes(c.locale)) {
      intl.add(c);
    }
  }
  const namespaces =
    options.namespaces ??
    (manifest && Object.values(manifest.locales).some((l) => "common" in l.namespaces)
      ? ["common"]
      : []);
  await intl.load(...namespaces);
  return intl;
}

/**
 * Formats one MessageFormat 2 message that isn't in a catalogue (from a CMS, say). Prefer
 * catalogues: they're checked at build time.
 */
export function formatMessage(
  source: string,
  locales: string | readonly string[],
  values?: MessageValues,
  options: { bidi?: boolean } = {},
): FormattedMessage {
  const message = call(() => new (engine().IntlMessage)(source, "mf2"));
  const f = call(() => message.format(list(locales), toArguments(values), options.bidi !== false));
  return formatted(f, undefined);
}

/**
 * Declares messages in code, with their source text and a note for translators.
 * `torso-intl extract` reads these into the source locale's catalogue; at run time this returns
 * the IDs, so `t(messages.items)` stays type-checked.
 */
export function defineMessages<
  const M extends Record<string, { message: string; description?: string }>,
>(messages: M): { readonly [K in keyof M]: K } {
  const ids = Object.create(null) as Record<string, string>;
  for (const id of Object.keys(messages)) {
    ids[id] = id;
  }
  return Object.freeze(ids) as { readonly [K in keyof M]: K };
}
