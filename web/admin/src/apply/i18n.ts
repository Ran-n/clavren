// The public pages' language: English, Galician or Spanish, the first of them in the browser's
// language list, or the one `?lang=` names (so a product can link to a fixed language; it is kept
// on the links between the form and the status page). The dashboard itself stays English.

import { formatPrice } from "../shared/format";
import { splitMinutes } from "../shared/trialTime";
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

/** The language the address chose, or `null` when the browser did. */
export const addressLocale = (): Locale | null => (fixedByAddress ? locale : null);

/** How each language writes dates and prices (English as the dashboard does). */
const DATE_LOCALES: Record<Locale, string> = { en: "en-GB", gl: "gl-ES", es: "es-ES" };

/** Whether the page is in Galician and the browser has no data to write it. Spanish stands in for
 * the numbers, which it writes the same; its month names are not Galician's. */
const lacksGalician = () => locale === "gl" && Intl.DateTimeFormat.supportedLocalesOf([DATE_LOCALES.gl]).length === 0;

/** A date in the page's language; all in numbers (31/12/2027) where the browser lacks Galician. */
function writeDate(value: string, options: { timeStyle?: "short"; timeZone?: string }): string {
  if (!lacksGalician()) return new Intl.DateTimeFormat(DATE_LOCALES[locale], { dateStyle: "medium", ...options }).format(new Date(value));
  const { timeStyle, timeZone } = options;
  const time = timeStyle ? ({ hour: "numeric", minute: "2-digit" } as const) : {};
  return new Intl.DateTimeFormat(DATE_LOCALES.es, { day: "numeric", month: "numeric", year: "numeric", ...time, timeZone }).format(new Date(value));
}

/** A whole day, as expiry dates are stored (UTC). */
export function formatDay(value: string): string {
  return writeDate(value, { timeZone: "UTC" });
}

/** A moment, where the browser is. */
export function formatMoment(value: string): string {
  return writeDate(value, { timeStyle: "short" });
}

/** A length of time in words, such as "1 hour 30 minutes". */
export function formatDuration(total: number): string {
  const { hours, minutes } = splitMinutes(total);
  const words = (count: number, one: MessageKey, many: MessageKey) => t(count === 1 ? one : many, { count });
  const inHours = hours > 0 ? words(hours, "time.hourOne", "time.hourMany") : "";
  const inMinutes = minutes > 0 ? words(minutes, "time.minuteOne", "time.minuteMany") : "";
  if (inHours && inMinutes) return t("time.hoursAndMinutes", { hours: inHours, minutes: inMinutes });
  return inHours || inMinutes;
}

/** A price in the page's language, such as 19,99 € or €19.99. A browser without Galician number
 * data writes it as Spanish does, which is the same (19,99 €), rather than in English. */
export function formatMoney(price: { amount: number; currency: string }): string {
  return formatPrice(price, DATE_LOCALES[lacksGalician() ? "es" : locale]);
}
