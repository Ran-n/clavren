// The buy pages: `/buy?product=<code>` and a purchase's own page. The payment provider sends the
// buyer back to `/buy/status?purchase=<id>`; the page takes the secret kept in this browser for
// that purchase and moves to `/buy/status#<secret>`, the address to bookmark. The secret stays in
// the fragment, so it never reaches the server's or any proxy's logs.

import { useEffect, useState } from "react";
import { BuyPage } from "./BuyPage";
import { t } from "./i18n";
import { kept } from "./purchaseSecrets";
import { purchaseStatusPath } from "./publicApi";
import { PurchaseStatusView } from "./PurchaseStatusView";

export const BUY_PATH = "/buy";
export const PURCHASE_PATH = "/buy/status";

function secretInFragment(): string {
  try {
    return decodeURIComponent(window.location.hash.slice(1));
  } catch {
    return ""; // a stray % in a mangled link: shown as incomplete
  }
}

/** The secret from the fragment, or the one kept for `?purchase=`, moved into the fragment. */
function findSecret(): string {
  const inFragment = secretInFragment();
  if (inFragment) return inFragment;
  const purchase = new URLSearchParams(window.location.search).get("purchase");
  const secret = purchase ? kept(purchase)?.secret : null;
  if (secret) window.history.replaceState(null, "", purchaseStatusPath(secret));
  return secret ?? "";
}

/** Puts the language the buyer paid in back in the address the payment provider returned them to,
 * which has none. Called before the page's language is chosen. */
export function restorePurchaseLanguage(): void {
  const { pathname, search, hash } = window.location;
  const address = new URLSearchParams(search);
  const purchase = address.get("purchase");
  if (pathname.replace(/\/+$/, "") !== PURCHASE_PATH || !purchase || address.has("lang")) return;
  const lang = kept(purchase)?.lang;
  if (!lang) return;
  address.set("lang", lang);
  window.history.replaceState(null, "", `${PURCHASE_PATH}?${address}${hash}`);
}

export function PurchaseRoute() {
  const [secret, setSecret] = useState(findSecret);
  useEffect(() => {
    document.title = t("purchase.title");
    const follow = () => setSecret(findSecret());
    window.addEventListener("hashchange", follow);
    return () => window.removeEventListener("hashchange", follow);
  }, []);
  return (
    <main className="apply">
      <h1>{t("purchase.title")}</h1>
      {secret ? (
        <PurchaseStatusView key={secret} secret={secret} />
      ) : (
        <p className="notice notice--error" role="alert">
          {t("purchase.incompleteLink")}
        </p>
      )}
    </main>
  );
}

export function BuyRoute() {
  const code = new URLSearchParams(window.location.search).get("product") ?? "";
  return (
    <main className="apply">
      {code ? (
        <BuyPage code={code} />
      ) : (
        <>
          <h1>{t("buy.headingPlain")}</h1>
          <p className="notice notice--info">{t("buy.unavailable")}</p>
        </>
      )}
    </main>
  );
}
