// The public pages: the front page at `/` with every application that takes requests or sells, a
// product's key page at `/apply?product=<code>` (how to get a key, Buy when it
// sells online, and the form when it takes applications), the form with a product picker at
// `/apply`, an application's private status page at `/apply/status#<secret>`, the buy page at
// `/buy?product=<code>` and a purchase's own page at `/buy/status`. They follow the system's light
// or dark theme.

import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { justUpdated } from "../updates/updateStorage";
import { ErrorBoundary } from "../shared/components/ErrorBoundary";
import { ApplyForm } from "./ApplyForm";
import { BUY_PATH, BuyRoute, PURCHASE_PATH, PurchaseRoute, restorePurchaseLanguage } from "./BuyRoutes";
import { FrontPage } from "./FrontPage";
import { langQuery, startLocale, t } from "./i18n";
import { KeyPage } from "./KeyPage";
import { NotFound } from "./NotFound";
import { StatusView } from "./StatusView";
import "../shared/theme.css";
import "../shared/styles/layout.css";
import "../shared/styles/buttons.css";
import "../shared/styles/forms.css";
import "../shared/styles/notices.css";
import "../shared/styles/toolbar.css";
import "../shared/styles/tables.css";
import "../shared/styles/inline-editing.css";
import "../shared/styles/confirm-strip.css";
import "../shared/styles/badges-stats.css";
import "../shared/styles/licences.css";
import "../shared/styles/bulk-bar.css";
import "../shared/styles/customer-field.css";
import "../shared/styles/pages.css";
import "../shared/styles/responsive.css";
import "../shared/styles/approve-form.css";
import "./apply.css";

const STATUS_PATH = "/apply/status";
const productInAddress = () => new URLSearchParams(window.location.search).get("product") ?? "";

/** The address without a slash at its end, which the server takes too. */
const pagePath = () => window.location.pathname.replace(/\/+$/, "");

function secretInAddress(): string {
  if (pagePath() !== STATUS_PATH) return "";
  try {
    return decodeURIComponent(window.location.hash.slice(1));
  } catch {
    return ""; // a stray % in a mangled link: shown as incomplete, which reloading can't fix
  }
}

function ApplyPage() {
  const [secret, setSecret] = useState(secretInAddress);
  const [justSent, setJustSent] = useState(false);
  useEffect(() => {
    const follow = () => {
      setSecret(secretInAddress());
      setJustSent(false);
    };
    window.addEventListener("hashchange", follow);
    window.addEventListener("popstate", follow);
    return () => {
      window.removeEventListener("hashchange", follow);
      window.removeEventListener("popstate", follow);
    };
  }, []);
  const product = pagePath() === STATUS_PATH ? "" : productInAddress();
  useEffect(() => {
    // the key page names its product in the title itself
    if (secret || !product) document.title = secret ? t("page.statusTitle") : t("page.applyTitle");
  }, [secret, product]);

  function sent(newSecret: string) {
    window.history.pushState(null, "", `${STATUS_PATH}${langQuery()}#${newSecret}`);
    setJustSent(true);
    setSecret(newSecret);
  }

  if (!secret && product) {
    return (
      <main className="apply">
        <KeyPage code={product} onSent={sent} />
      </main>
    );
  }
  return (
    <main className="apply">
      <h1>{secret ? t("page.statusTitle") : t("page.applyTitle")}</h1>
      {secret ? (
        <StatusView key={secret} secret={secret} justSent={justSent} />
      ) : pagePath() === STATUS_PATH ? (
        <p className="notice notice--error" role="alert">
          {t("page.incompleteLink")}
        </p>
      ) : (
        <ApplyForm onSent={sent} />
      )}
    </main>
  );
}

/** The page the address names. */
function PublicPage() {
  const path = pagePath();
  if (path === PURCHASE_PATH) return <PurchaseRoute />;
  if (path === BUY_PATH) return <BuyRoute />;
  if (path === "") return <FrontPage />;
  if (["/apply", STATUS_PATH, "/apply.html"].includes(path)) return <ApplyPage />;
  return <NotFound />;
}

// The dashboard was at `/` until 0.8.0: updating to it from the old Overview reloads this address,
// and the administrator belongs in the dashboard.
if (window.location.pathname === "/" && justUpdated()) window.location.replace("/admin");

restorePurchaseLanguage();
startLocale();
const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("apply.html is missing the #root element");
createRoot(rootElement).render(
  <StrictMode>
    <ErrorBoundary message={t("page.failed")} reload={t("page.reload")}>
      <PublicPage />
    </ErrorBoundary>
  </StrictMode>,
);
