// The admin's own account: password, authenticator app, recovery codes, other sessions, paired
// devices, API tokens, and the About card (this page is the dashboard's settings).

import { useTitle } from "../shared/hooks";
import { AboutCard } from "./AboutCard";
import { useSignedIn } from "../shared/session";
import { AuthenticatorSection } from "./AuthenticatorSection";
import { DevicesSection } from "./DevicesSection";
import { PasswordSection } from "./PasswordSection";
import { RecoveryCodesSection } from "./RecoveryCodesSection";
import { SessionsSection } from "./SessionsSection";
import { TokensSection } from "./TokensSection";

export function AccountPage() {
  useTitle("Account");
  const session = useSignedIn();
  return (
    <section className="page">
      <h1>Account</h1>
      <p className="muted">Signed in as {session.admin.username}.</p>
      <PasswordSection />
      <AuthenticatorSection />
      <RecoveryCodesSection />
      <SessionsSection />
      <DevicesSection />
      <TokensSection />
      <AboutCard />
    </section>
  );
}
