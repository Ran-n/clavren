// One licence: every field (customer, expiry, notes and a revoked licence's reason edited in
// place), its key (Reveal/Copy), Copy message, Reset (only while in use), Revoke (unless revoked),
// Delete (in any state, back to the list), and every computer it was ever activated on.

import { ErrorNotice, Loading } from "../shared/components/Notice";
import { useTitle } from "../shared/hooks";
import { Link } from "../shared/router";
import { ActivationHistory } from "./ActivationHistory";
import { LicenceActions } from "./LicenceActions";
import { LicenceDetails } from "./LicenceDetails";
import { useLicenceActions } from "./useLicenceActions";
import { useLicenceDetail } from "./useLicenceDetail";
import { LicenceBadges } from "../shared/components/Badge";

export function LicenceDetailPage({ id }: { id: string }) {
  useTitle("Licence");
  const { licence, setLicence, error } = useLicenceDetail(id);
  const actions = useLicenceActions(id, setLicence);

  if (!licence) return error ? <ErrorNotice error={error} /> : <Loading />;
  return (
    <section className="page">
      <p className="breadcrumb">
        <Link to="/licences">Licences</Link>
      </p>
      <h1>
        Licence <LicenceBadges state={licence.state} test={licence.is_test} />
      </h1>
      <LicenceDetails licence={licence} onChange={setLicence} />
      <LicenceActions licence={licence} actions={actions} />
      <h2>Computers</h2>
      <ActivationHistory licenceId={licence.id} key={actions.history} />
    </section>
  );
}
