/**
 * How `<T>` isolates values and marks a fallback language on the web: `<bdi>` elements (which
 * screen readers and copy-paste handle cleanly, unlike control characters) and `lang`.
 */
import type { ReactNode } from "react";

/** Wraps a formatted value so its direction can't spill into the sentence. */
export function isolate(value: string, dir: "ltr" | "rtl" | "auto", key: number): ReactNode {
  return (
    <bdi key={key} dir={dir}>
      {value}
    </bdi>
  );
}

/** Marks text written in another language than the UI's, so it's read with the right voice. */
export function inLanguage(children: ReactNode, lang: string, dir: "ltr" | "rtl"): ReactNode {
  return (
    <span lang={lang} dir={dir}>
      {children}
    </span>
  );
}

/** Whether values are isolated with elements (web) or with Unicode isolates (React Native). */
export const ISOLATES_WITH_ELEMENTS = true;
