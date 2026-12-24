// The dashboard: the sign-in page until there is a session, then the page the address names,
// starting from the last page the admin had open.

import { useEffect, useRef } from "react";
import { AccountPage } from "./account/AccountPage";
import { ActivationsPage } from "./activations/ActivationsPage";
import { ApplicationsPage } from "./applications/ApplicationsPage";
import { PurchasesPage } from "./purchases/PurchasesPage";
import { AuditPage } from "./audit/AuditPage";
import { CustomersPage } from "./customers/CustomersPage";
import { LicenceDetailPage } from "./licences/LicenceDetailPage";
import { LicencesPage } from "./licences/LicencesPage";
import { LoginPage } from "./login/LoginPage";
import { OverviewPage } from "./overview/OverviewPage";
import { ProductsPage } from "./products/ProductsPage";
import { ErrorBoundary } from "./shared/components/ErrorBoundary";
import { Loading, Notice } from "./shared/components/Notice";
import { PreferencesProvider, usePreferences } from "./shared/preferences";
import { Link, navigate, useLocation } from "./shared/router";
import { SessionProvider, useSession } from "./shared/session";
import { UpdatesProvider } from "./updates/UpdatesProvider";
import { Layout } from "./shell/Layout";

const LICENCE_PATH = /^\/licences\/([0-9a-f-]{36})$/;

function Page() {
  const { path } = useLocation();
  const licence = LICENCE_PATH.exec(path)?.[1];
  if (licence) return <LicenceDetailPage id={licence} key={licence} />;
  switch (path) {
    case "/":
      return <OverviewPage />;
    case "/licences":
      return <LicencesPage />;
    case "/customers":
      return <CustomersPage />;
    case "/products":
      return <ProductsPage />;
    case "/activations":
      return <ActivationsPage />;
    case "/applications":
      return <ApplicationsPage />;
    case "/purchases":
      return <PurchasesPage />;
    case "/audit":
      return <AuditPage />;
    case "/account":
      return <AccountPage />;
    default:
      return (
        <Notice tone="warning">
          There is no page here. <Link to="/">Go to the Overview</Link>.
        </Notice>
      );
  }
}

/** The page, behind its own error boundary: a page that fails leaves the header working, and
 * going to another page starts afresh. */
function GuardedPage() {
  const { path } = useLocation();
  return (
    <ErrorBoundary key={path}>
      <Page />
    </ErrorBoundary>
  );
}

/** After signing in at the dashboard's own address, go back to the page the admin was last on. */
function RestoreLastPage() {
  const { preferences } = usePreferences();
  const { path } = useLocation();
  const restored = useRef(false);
  useEffect(() => {
    if (restored.current) return;
    restored.current = true;
    const last = preferences.last_page;
    if (path === "/" && last && last !== "/") navigate(last, { replace: true });
  }, [path, preferences.last_page]);
  return null;
}

/** `switched`: this page just changed to another admin's session; it stays on the same page. */
function SignedIn({ switched }: { switched: boolean }) {
  return (
    <PreferencesProvider loading={<Loading label="Loading your settings…" />}>
      {!switched && <RestoreLastPage />}
      <UpdatesProvider>
        <Layout>
          <GuardedPage />
        </Layout>
      </UpdatesProvider>
    </PreferencesProvider>
  );
}

function Root() {
  const { state } = useSession();
  if (state.status === "loading") return <Loading />;
  if (state.status === "signed_out") return <LoginPage ended={state.ended} error={state.error} />;
  // another admin's session starts afresh: none of the previous admin's settings or state carry over
  return <SignedIn key={state.session.admin.id} switched={state.switched !== undefined} />;
}

export function App() {
  return (
    <SessionProvider>
      <Root />
    </SessionProvider>
  );
}
