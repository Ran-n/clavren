// The public API the pages use (`/api/v1/applications` and `/api/v1/purchases`), and what each of
// its errors means to an applicant or a buyer. Nothing here touches the dashboard's session.

import { failureOf, jsonOf, reach, Unreachable } from "../shared/http";
import { currentLocale, langQuery, t, type MessageKey } from "./i18n";

export type FormProduct = { code: string; name: string; description: string | null };
export type Form = { products: FormProduct[]; turnstile_site_key: string | null };
export type KeyPage = {
  code: string;
  name: string;
  description: string | null;
  /** The default text (English), for a language without its own. */
  key_instructions: string | null;
  key_instructions_gl: string | null;
  key_instructions_es: string | null;
  accepts_applications: boolean;
  price: Price | null;
  /** Whether the product can be bought online now. */
  sells_online: boolean;
  logo_url: string | null;
  /** The application's own page on the seller's website. */
  website_url: string | null;
  /** How long it can be used without a key, in minutes; `null` when it has no trial. */
  trial_minutes: number | null;
};
/** A product on the front page. */
export type ListedProduct = Pick<KeyPage, "code" | "name" | "description" | "price" | "logo_url">;
export type Price = { amount: number; currency: string };
export type Created = { application: string; secret: string };
export type Status = {
  application: string;
  product: string;
  status: "pending" | "approved" | "rejected" | "withdrawn";
  created_at: string;
  decided_at: string | null;
  reason: string | null;
  key: string | null;
  licence_expires_at: string | null;
};

export class PublicError extends Error {
  constructor(
    readonly code: string,
    message: string,
    readonly retryAfterSeconds?: number,
  ) {
    super(message);
  }
}

/** The server's error codes the pages explain in words of their own. */
const EXPLAINED = [
  "network",
  "product_unavailable",
  "application_pending",
  "application_unknown",
  "human_check_failed",
  "payments_unavailable",
  "purchase_unknown",
  "internal_error",
];

function rateLimited(seconds: number | undefined): string {
  const minutes = Math.max(1, Math.ceil((seconds ?? 60) / 60));
  return t(minutes === 1 ? "error.rateLimitedOne" : "error.rateLimitedMany", { minutes });
}

/** The error in plain words, with what to do, in the page's language. */
export function explain(error: unknown): string {
  if (!(error instanceof PublicError)) return t("error.unexpected");
  if (error.code === "rate_limited") return rateLimited(error.retryAfterSeconds);
  if (error.code === "invalid_request") {
    // the server's own words name the field, but only in English
    const own = currentLocale() === "en" && error.message;
    return own ? `${error.message.charAt(0).toUpperCase()}${error.message.slice(1)}.` : t("error.invalid_request");
  }
  if (EXPLAINED.includes(error.code)) return t(`error.${error.code}` as MessageKey);
  console.error("the licence server answered an error code these pages don't know", error.code);
  return t("error.unknown");
}

async function call<T>(method: "GET" | "POST", path: string, body?: unknown): Promise<T> {
  let response: Response;
  try {
    response = await reach(`/api/v1${path}`, {
      method,
      headers: body === undefined ? {} : { "Content-Type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
      credentials: "omit",
    });
  } catch (error: unknown) {
    if (error instanceof Unreachable) throw new PublicError("network", "");
    throw error;
  }
  if (!response.ok) {
    const { code, message, retryAfterSeconds } = await failureOf(response);
    throw new PublicError(code, message, retryAfterSeconds);
  }
  const parsed = await jsonOf<T>(response);
  if (parsed === null) throw new PublicError("internal_error", "");
  return parsed;
}

export const loadProducts = () => call<{ products: ListedProduct[] }>("GET", "/applications/products");

export const loadForm = () => call<Form>("GET", "/applications/form");

export const loadKeyPage = (code: string) => call<KeyPage>("GET", `/applications/products/${encodeURIComponent(code)}`);

export type Application = { product: string; name: string; email: string; message: string; turnstileToken: string | null };

export const sendApplication = (application: Application) =>
  call<Created>("POST", "/applications", {
    product: application.product,
    name: application.name,
    email: application.email,
    message: application.message.trim() || undefined,
    source: "web",
    turnstile_token: application.turnstileToken ?? undefined,
  });

export const askStatus = (secret: string) => call<Status>("POST", "/applications/status", { secret });

/** The page that shows how the application with `secret` went. The secret is in the fragment, so
 * it never reaches the server's or any proxy's logs. */
export function statusLink(secret: string): string {
  return `${window.location.origin}/apply/status${langQuery()}#${secret}`;
}

export type PurchaseStarted = { purchase: string; secret: string; checkout_url: string };
export type Purchase = {
  purchase: string;
  product: string | null;
  /** A status this page doesn't know (a newer server) reads as "changed". */
  status: "pending" | "paid" | "ended" | "refunded" | (string & {});
  quantity: number;
  unit_price: Price;
  created_at: string;
  paid_at: string | null;
  keys: string[];
};

export const startPurchase = (product: string, quantity: number) =>
  call<PurchaseStarted>("POST", "/purchases", { product, quantity, method: "card" });

export const askPurchase = (secret: string) => call<Purchase>("POST", "/purchases/status", { secret });

/** `page` for the product, in the language the address chose. */
function productPage(page: string, code: string): string {
  const lang = langQuery();
  return `${page}${lang ? `${lang}&` : "?"}product=${encodeURIComponent(code)}`;
}

/** The product's key page. */
export const keyPageLink = (code: string) => productPage("/apply", code);

/** The product's buy page. */
export const buyLink = (code: string) => productPage("/buy", code);

/** The list of every application. */
export const frontPageLink = () => `/${langQuery()}`;

/** The purchase's own page; the secret is in the fragment, so it never reaches any log. */
export function purchaseStatusPath(secret: string): string {
  return `/buy/status${langQuery()}#${secret}`;
}
