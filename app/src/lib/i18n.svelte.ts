// The language the window speaks. Texts are written in place as pairs,
// `t("Bereit", "Ready")`, so both versions stay next to each other. Templates
// that call `t` update by themselves when the language changes; values
// computed once in a <script> block need `$derived` to follow.

export type Lang = "de" | "en";

/** German if the browser (and so the system) speaks German. Replaced by the
 *  backend's choice as soon as the app settings arrive. */
const initial: Lang = typeof navigator !== "undefined" && navigator.language?.startsWith("de") ? "de" : "en";

export const i18n = $state<{ lang: Lang }>({ lang: initial });

export function t(de: string, en: string): string {
  return i18n.lang === "en" ? en : de;
}

/** Locale for numbers and dates. */
export function locale(): string {
  return i18n.lang === "en" ? "en-GB" : "de-DE";
}
