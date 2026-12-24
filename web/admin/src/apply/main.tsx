// The public pages: a product's key page at `/apply?product=<code>` (how to get a key, Buy when it
// sells online, and the form when it takes applications), the form with a product picker at
// `/apply`, an application's private status page at `/apply/status#<secret>`, the buy page at
// `/buy?product=<code>` and a purchase's own page at `/buy/status`. They follow the system's light
// or dark theme.

import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { ErrorBoundary } from "../shared/components/ErrorBoundary";
import { ApplyForm } from "./ApplyForm";
import { BUY_PATH, BuyRoute, PURCHASE_PATH, PurchaseRoute } from "./BuyRoutes";
import { langQuery, startLocale, t } from "./i18n";
import { KeyPage } from "./KeyPage";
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

function secretInAddress(): string {
  if (window.location.pathname !== STATUS_PATH) return "";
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
    const follow = () => setSecret(secretInAddress());
    window.addEventListener("hashchange", follow);
    window.addEventListener("popstate", follow);
    return () => {
      window.removeEventListener("hashchange", follow);
      window.removeEventListener("popstate", follow);
    };
  }, []);
  const product = window.location.pathname === STATUS_PATH ? "" : productInAddress();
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
        <StatusView secret={secret} justSent={justSent} />
      ) : window.location.pathname === STATUS_PATH ? (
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
  const path = window.location.pathname;
  if (path === PURCHASE_PATH) return <PurchaseRoute />;
  if (path === BUY_PATH) return <BuyRoute />;
  return <ApplyPage />;
}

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
