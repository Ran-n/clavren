// The public pages' language: English, Galician or Spanish, the first of them in the browser's
// language list, or the one `?lang=` names (so a product can link to a fixed language; it is kept
// on the links between the form and the status page). The dashboard itself stays English.

import { formatPrice } from "../shared/format";
import { en, type Messages } from "./locales/en";
import { es } from "./locales/es";
import { gl } from "./locales/gl";

export const LOCALES = { en, gl, es } satisfies Record<string, Messages>;
export type Locale = keyof typeof LOCALES;
export type MessageKey = keyof Messages;

const isLocale = (code: string): code is Locale => Object.hasOwn(LOCALES, code);

/** `?lang=` when it names a locale, else the first browser language that is one, else English. */
export function pickLocale(languages: readonly string[], search: string): Locale {
  const asked = new URLSearchParams(search).get("lang")?.toLowerCase() ?? "";
  if (isLocale(asked)) return asked;
  const found = languages.map((language) => language.toLowerCase().split("-")[0] ?? "").find(isLocale);
  return found ?? "en";
}

let locale: Locale = "en";
/** Whether the address chose the language, so the links built here keep it. */
let fixedByAddress = false;

/** Chooses the language once, at start: the page's `lang`, and what `t` and the dates use. */
export function startLocale(): Locale {
  locale = pickLocale(navigator.languages, window.location.search);
  fixedByAddress = new URLSearchParams(window.location.search).get("lang")?.toLowerCase() === locale;
  document.documentElement.lang = locale;
  return locale;
}

export const currentLocale = () => locale;

/** The text of `key` in the chosen language, with each `{name}` filled in. */
export function t(key: MessageKey, values: Record<string, string | number> = {}): string {
  return LOCALES[locale][key].replace(/\{(\w+)\}/g, (whole, name: string) => (name in values ? String(values[name]) : whole));
}

/** `?lang=xx` when the address chose the language, for the links between the pages. */
export const langQuery = () => (fixedByAddress ? `?lang=${locale}` : "");

/** How each language writes dates and prices (English as the dashboard does). */
const DATE_LOCALES: Record<Locale, string> = { en: "en-GB", gl: "gl-ES", es: "es-ES" };

/** A whole day, as expiry dates are stored (UTC). */
export function formatDay(value: string): string {
  return new Intl.DateTimeFormat(DATE_LOCALES[locale], { dateStyle: "medium", timeZone: "UTC" }).format(new Date(value));
}

/** A moment, where the browser is. */
export function formatMoment(value: string): string {
  return new Intl.DateTimeFormat(DATE_LOCALES[locale], { dateStyle: "medium", timeStyle: "short" }).format(new Date(value));
}

/** A price in the page's language, such as 19,99 € or €19.99. A browser without Galician number
 * data writes it as Spanish does, which is the same (19,99 €), rather than in English. */
export function formatMoney(price: { amount: number; currency: string }): string {
  const wanted = DATE_LOCALES[locale];
  const known = Intl.NumberFormat.supportedLocalesOf([wanted]).length > 0;
  return formatPrice(price, known || locale !== "gl" ? wanted : DATE_LOCALES.es);
}
