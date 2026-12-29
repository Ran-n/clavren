// The public pages' fixed answers, for the rendered tests: an application's status, a product's key
// page and a purchase's status, as the public API would answer them.

import type { Page } from "@playwright/test";

/** What the status page shows, fixed: the real secret of an application isn't kept between runs. */
export function applicationStatus(status: string, extra: object = {}) {
  return {
    application: "00000000-0000-7000-8000-000000000003",
    product: "avalio-lite",
    status,
    created_at: "2027-03-01T08:40:00Z",
    decided_at: status === "pending" ? null : "2027-03-01T09:10:00Z",
    reason: null,
    key: null,
    licence_expires_at: null,
    server_time: "2027-03-01T09:30:00Z",
    ...extra,
  };
}

/** A product's key page as `GET /api/v1/applications/products/avalio-lite` answers, fixed. */
export function keyPage(extra: object = {}) {
  return {
    code: "avalio-lite",
    name: "Avalio Lite",
    description: "Gradebook for one teacher",
    key_instructions: "Schools get one key per teacher for free: write to licences@example.com from your school address.\nEveryone else can buy one at https://example.com/avalio.",
    key_instructions_gl: "Os centros teñen unha clave de balde por docente: escribe a licences@example.com desde o enderezo do centro.\nOs demais poden mercar unha en https://example.com/avalio.",
    key_instructions_es: null,
    accepts_applications: true,
    price: null,
    sells_online: false,
    logo_url: null,
    website_url: null,
    trial_minutes: null,
    server_time: "2027-03-01T09:30:00Z",
    ...extra,
  };
}

export async function answerKeyPage(page: Page, status: number, body: object): Promise<void> {
  await page.route("**/api/v1/applications/products/*", (route) => route.fulfill({ status, json: body }));
}

/** A made-up logo, as the server would serve it. */
const LOGO = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="15" fill="#2f54d6"/><path d="M17 34 27 44 47 22" fill="none" stroke="#fff" stroke-width="7"/></svg>`;
const LOGO_URL = "/api/v1/applications/products/avalio-lite/logo?v=1";

/** What a product with a logo and a website adds to its key page. */
export const PICTURED = { logo_url: LOGO_URL, website_url: "https://example.com/avalio-lite/" };

/** Answers every logo, public or in the dashboard, with the made-up one. */
export async function answerLogo(page: Page): Promise<void> {
  await page.route("**/api/**/products/*/logo?*", (route) => route.fulfill({ contentType: "image/svg+xml", body: LOGO }));
}

/** The front page's products: with a logo and a price, with neither, and free with a long text. */
export function frontProducts() {
  const row = (code: string, name: string, description: string | null, extra: object = {}) => ({ code, name, description, price: null, logo_url: null, ...extra });
  return [
    row("avalio-lite", "Avalio Lite", "Gradebook for one teacher", { price: { amount: 1999, currency: "EUR" }, logo_url: LOGO_URL }),
    row("reixa", "Reixa", null),
    row("timetable", "Timetable", "Builds a whole school's timetable from its teachers, rooms and groups, and says which wishes can't all be met at once and why", { price: { amount: 0, currency: "EUR" } }),
  ];
}

export async function answerProducts(page: Page, products: object[]): Promise<void> {
  await page.route("**/api/v1/applications/products", (route) => route.fulfill({ json: { products, server_time: "2027-03-01T09:30:00Z" } }));
}

export async function answerStatus(page: Page, body: object): Promise<void> {
  await page.route("**/api/v1/applications/status", (route) => route.fulfill({ json: body }));
}

/** The key page of a product that sells online at 19,99 €. */
export const sellingKeyPage = (extra: object = {}) => keyPage({ price: { amount: 1999, currency: "EUR" }, sells_online: true, ...extra });

/** What a purchase's page shows, fixed. */
export function purchaseStatus(status: string, extra: object = {}) {
  return {
    purchase: "00000000-0000-7000-8000-000000000004",
    product: "avalio-lite",
    status,
    quantity: 3,
    unit_price: { amount: 1999, currency: "EUR" },
    created_at: "2027-03-01T09:20:00Z",
    paid_at: status === "paid" ? "2027-03-01T09:21:00Z" : null,
    keys: status === "paid" ? ["BRN-7KPX-4M9D-QW2R-8NFC", "BRN-2HJM-9QXT-6WCP-3RKD", "BRN-5TGB-8YHN-1UJM-4IKL"] : [],
    server_time: "2027-03-01T09:30:00Z",
    ...extra,
  };
}

export async function answerPurchase(page: Page, status: number, body: object): Promise<void> {
  await page.route("**/api/v1/purchases/status", (route) => route.fulfill({ status, json: body }));
}

/** The Purchases page's rows, fixed: one pending, one paid with three keys, one paid after its
 * product was deleted (no keys), one ended, then paid ones partly refunded, refunded, disputed and
 * with the dispute lost. */
export function purchaseRows() {
  const product = { id: "00000000-0000-7000-8000-000000000010", code: "avalio-lite", name: "Avalio Lite" };
  const customer = { id: "00000000-0000-7000-8000-000000000011", name: "Marta Iglesias", email: "marta@example.com" };
  const price = { amount: 1999, currency: "EUR" };
  const row = (n: number, state: string, extra: object) => ({
    id: `00000000-0000-7000-8000-00000000002${n}`,
    product,
    customer: null,
    state,
    quantity: 1,
    unit_price: price,
    total: price,
    method: "card",
    provider: "stripe",
    payment_ref: null,
    created_at: `2027-03-01T0${9 - n}:00:00Z`,
    paid_at: null,
    ended_at: null,
    keys_collected_at: null,
    refunded: null,
    refunded_at: null,
    disputed_at: null,
    dispute_lost_at: null,
    licences: [],
    ...extra,
  });
  const paid = { customer, paid_at: "2027-03-01T08:05:00Z", payment_ref: "pi_3Q0example" };
  return [
    row(0, "pending", {}),
    row(1, "paid", { ...paid, quantity: 3, total: { amount: 5997, currency: "EUR" }, keys_collected_at: "2027-03-01T08:06:00Z", licences: ["00000000-0000-7000-8000-000000000031", "00000000-0000-7000-8000-000000000032", "00000000-0000-7000-8000-000000000033"] }),
    row(2, "paid", { ...paid, product: null }),
    row(3, "ended", { ended_at: "2027-03-01T07:00:00Z" }),
    row(4, "paid", { ...paid, refunded: { amount: 500, currency: "EUR" }, refunded_at: "2027-03-02T10:00:00Z", licences: ["00000000-0000-7000-8000-000000000034"] }),
    row(5, "paid", { ...paid, refunded: price, refunded_at: "2027-03-02T11:00:00Z", licences: ["00000000-0000-7000-8000-000000000035"] }),
    row(6, "paid", { ...paid, disputed_at: "2027-03-03T09:00:00Z", licences: ["00000000-0000-7000-8000-000000000036"] }),
    row(7, "paid", { ...paid, disputed_at: "2027-03-03T09:00:00Z", dispute_lost_at: "2027-03-20T09:00:00Z", licences: ["00000000-0000-7000-8000-000000000037"] }),
  ];
}
