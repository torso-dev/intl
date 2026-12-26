/**
 * React and React Native bindings: `<IntlProvider>`, `useIntl()` and `<T>`, which renders a
 * message's markup through your components and isolates its values (`<bdi>` on the web, Unicode
 * isolates on React Native) so a right-to-left name can't scramble a left-to-right sentence.
 */
import {
  Fragment,
  cloneElement,
  createContext,
  isValidElement,
  useContext,
  useEffect,
  useMemo,
  type ReactElement,
  type ReactNode,
} from "react";

import type { Intl } from "./intl";
import { inLanguage, isolate } from "./platform";
import type { FormattedMessage, MessageId, MessagePart, ValuesOf } from "./types";

const IntlContext = createContext<Intl | null>(null);

/** Props for {@link IntlProvider}. */
export interface IntlProviderProps {
  /** From `createIntl`. Pass a new one (from `intl.withLocale`) to switch language. */
  intl: Intl;
  /**
   * Web only: keep `<html lang dir>` in step with the locale (default `true` in a browser), so
   * screen readers pick the right voice and the page mirrors for RTL.
   */
  document?: boolean;
  /** The app. */
  children?: ReactNode;
}

/** Makes `intl` available to `useIntl()` and `<T>` below it. */
export function IntlProvider({ intl, document: syncDocument = true, children }: IntlProviderProps) {
  useEffect(() => {
    const doc = (globalThis as { document?: { documentElement?: { lang: string; dir: string } } })
      .document;
    if (!syncDocument || !doc?.documentElement) {
      return;
    }
    doc.documentElement.lang = intl.locale;
    doc.documentElement.dir = intl.dir;
  }, [intl, syncDocument]);
  return <IntlContext.Provider value={intl}>{children}</IntlContext.Provider>;
}

/** What {@link useIntl} returns. */
export interface UseIntl {
  /** The `Intl` from the nearest provider. */
  intl: Intl;
  /** `intl.t`, bound. */
  t: Intl["t"];
  /** `intl.format`, bound. */
  format: Intl["format"];
  /** The UI's locale. */
  locale: string;
  /** The UI's direction. */
  dir: "ltr" | "rtl";
}

/** The nearest provider's `Intl`. Throws outside an {@link IntlProvider}. */
export function useIntl(): UseIntl {
  const intl = useContext(IntlContext);
  if (!intl) {
    throw new Error("Torso Intl: useIntl() and <T> need an <IntlProvider> above them");
  }
  return useMemo(
    () => ({
      intl,
      t: intl.t.bind(intl) as Intl["t"],
      format: intl.format.bind(intl) as Intl["format"],
      locale: intl.locale,
      dir: intl.dir,
    }),
    [intl],
  );
}

/**
 * Renders a message's markup: an element to clone with the tag's content as its children
 * (`<a href="/terms" />`), or a function given the content and the tag's options. Options come
 * from translators: don't spread them onto elements unchecked (a `href` could be `javascript:`).
 */
export type MarkupComponent =
  | ReactElement
  | ((children: ReactNode, options: Readonly<Record<string, string>>) => ReactNode);

/** Props for {@link T}. */
export type TProps<K extends MessageId = MessageId> = {
  /** The message ID. */
  id: K;
  /** The message's arguments. */
  values?: ValuesOf<K>;
  /** Components for the message's markup, by tag name. A tag without one renders its content. */
  components?: Readonly<Record<string, MarkupComponent>>;
};

function language(tag: string): string {
  return tag.split("-")[0]!.toLowerCase();
}

function needsIsolation(p: MessagePart, messageDir: "ltr" | "rtl"): boolean {
  if (p.dir === undefined) {
    return false;
  }
  return !(p.dir === "ltr" && messageDir === "ltr" && !p.isolate);
}

function render(
  m: FormattedMessage,
  components: Readonly<Record<string, MarkupComponent>> | undefined,
): ReactNode {
  type Frame = { name?: string; options: Readonly<Record<string, string>>; children: ReactNode[] };
  const stack: Frame[] = [{ options: {}, children: [] }];
  const apply = (name: string, options: Frame["options"], children: ReactNode[], key: number) => {
    const c = Object.hasOwn(components ?? {}, name) ? components![name] : undefined;
    const content = children.length === 0 ? undefined : children;
    if (c === undefined) {
      return <Fragment key={key}>{content}</Fragment>;
    }
    if (isValidElement(c)) {
      return cloneElement(c, { key }, content);
    }
    return <Fragment key={key}>{c(content, options)}</Fragment>;
  };
  m.parts.forEach((p, key) => {
    const top = stack[stack.length - 1]!;
    if (p.type === "text") {
      top.children.push(p.value);
    } else if (p.type === "markup") {
      const options = p.options ?? {};
      if (p.kind === "open") {
        stack.push({ name: p.name!, options, children: [] });
      } else if (p.kind === "standalone") {
        top.children.push(apply(p.name!, options, [], key));
      } else if (stack.length > 1 && top.name === p.name) {
        stack.pop();
        stack[stack.length - 1]!.children.push(apply(top.name!, top.options, top.children, key));
      }
      // A stray close tag is ignored.
    } else {
      const value = p.type === "fallback" ? `{${p.value}}` : p.value;
      top.children.push(needsIsolation(p, m.dir) ? isolate(value, p.dir ?? "auto", key) : value);
    }
  });
  // Close anything left open.
  while (stack.length > 1) {
    const f = stack.pop()!;
    stack[stack.length - 1]!.children.push(apply(f.name!, f.options, f.children, -stack.length));
  }
  return <>{stack[0]!.children}</>;
}

/**
 * A translated message, with its markup rendered by `components` and its values isolated. When
 * the message came from a fallback locale (a missing translation), it's marked with that
 * language so assistive technology reads it correctly.
 */
export function T<K extends MessageId>({ id, values, components }: TProps<K>): ReactNode {
  const { intl } = useIntl();
  const m = intl.format(id, values);
  const content = render(m, components);
  if (m.locale !== undefined && language(m.locale) !== language(intl.locale)) {
    return inLanguage(content, m.locale, m.dir);
  }
  return content;
}
