// What an address with no page shows, with the way to the front page.

import { useEffect } from "react";
import { frontPageLink } from "./publicApi";
import { t } from "./i18n";

export function NotFound() {
  useEffect(() => {
    document.title = t("page.notFound");
  }, []);
  return (
    <main className="apply">
      <h1>{t("page.notFound")}</h1>
      <p className="front-intro">
        <a href={frontPageLink()}>{t("page.toFront")}</a>
      </p>
    </main>
  );
}
