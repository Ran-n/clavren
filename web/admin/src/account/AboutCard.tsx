// The About card at the end of the Account page (the dashboard's settings): what Clavren is, which
// version and build this server runs, who makes it, its licence and where to find more.

import { PROJECT } from "../shared/project";
import { useUpdates } from "../updates/UpdatesProvider";

function External({ url, children }: { url: string; children: string }) {
  return (
    <a href={url} target="_blank" rel="noopener noreferrer">
      {children}
    </a>
  );
}

/** The original logo follows the system's colour scheme; the dashboard's own light and dark themes
 * get a copy with only that scheme's colours, so the logo always contrasts with the card. */
function BrerenLogo() {
  return (
    <a className="about__company" href={PROJECT.company.url} target="_blank" rel="noopener noreferrer">
      <img className="about__logo about__logo--system" src="/breren-logo.svg" alt="Breren" width={48} height={48} />
      <img className="about__logo about__logo--light" src="/breren-logo-light.svg" alt="Breren" width={48} height={48} />
      <img className="about__logo about__logo--dark" src="/breren-logo-dark.svg" alt="Breren" width={48} height={48} />
      {/* the visible logo's alt text already names the link */}
      <span aria-hidden="true">{PROJECT.company.name}</span>
    </a>
  );
}

export function AboutCard() {
  const { updates } = useUpdates();
  const build = updates ? (updates.updater_installed ? "installed release" : "built from source") : null;
  return (
    <section className="card account-card about" aria-label="About">
      <h2>About</h2>
      <p>
        <strong>{PROJECT.name}</strong> · {PROJECT.description}
      </p>
      <p className="muted">
        Version {updates?.running_version ?? "…"}
        {build && ` (${build})`}
      </p>
      <p>Author: {PROJECT.author}</p>
      <BrerenLogo />
      <p>
        Licence: <External url={PROJECT.licence.url}>{PROJECT.licence.name}</External>
      </p>
      <ul className="about__links">
        {PROJECT.links.map((link) => (
          <li key={link.label}>
            <External url={link.url}>{link.label}</External>
          </li>
        ))}
      </ul>
    </section>
  );
}
