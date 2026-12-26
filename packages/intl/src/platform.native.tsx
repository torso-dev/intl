/**
 * How `<T>` isolates values and marks a fallback language on React Native: there's no `<bdi>`,
 * so values get Unicode isolates (FSI/LRI/RLI … PDI), which iOS and Android text layout honour,
 * and a fallback language is set on a nested `Text` for VoiceOver and TalkBack.
 */
import type { ReactNode } from "react";
import { Text } from "react-native";

const OPEN = { ltr: "⁦", rtl: "⁧", auto: "⁨" } as const;

/** Wraps a formatted value in Unicode isolates. */
export function isolate(value: string, dir: "ltr" | "rtl" | "auto", _key: number): ReactNode {
  return `${OPEN[dir]}${value}⁩`;
}

/** Marks text written in another language than the UI's. */
export function inLanguage(children: ReactNode, lang: string, _dir: "ltr" | "rtl"): ReactNode {
  return <Text accessibilityLanguage={lang}>{children}</Text>;
}

/** Whether values are isolated with elements (web) or with Unicode isolates (React Native). */
export const ISOLATES_WITH_ELEMENTS = false;
