// A product's "how to get a key" page at `/apply?product=<code>`: its logo and a link to its page
// on the website, its trial without a key when it has one, the administrator's instructions in the visitor's language, Buy a key when it sells online (the main action, on its own row), and the
// application form when the product takes applications. Applications link
// to it from their key prompt (`Client::get_key_url()`), so its text changes for every installed
// copy at once. The instructions are plain text: line breaks are kept and `https://` addresses
// become links, built as React elements so the text can never add markup.

import { Fragment, useEffect, useState, type ReactNode } from "react";
import { Loading } from "../shared/components/Notice";
import { ApplyForm } from "./ApplyForm";
import { currentLocale, formatDuration, formatMoney, t, type Locale } from "./i18n";
import { ProductLogo } from "./ProductLogo";
import { buyLink, explain, loadKeyPage, PublicError, type KeyPage as KeyPageData } from "./publicApi";

const LINK = /(https:\/\/\S+)/g;
/** Punctuation that ends a sentence rather than the address. */
const TRAILING = /[.,;:!?)\]]+$/;

/** `text` with its `https://` addresses as links that open in a new tab. */
export function linkify(text: string): ReactNode[] {
  return text.split(LINK).map((part, index) => {
    if (index % 2 === 0) return <Fragment key={index}>{part}</Fragment>;
    const trailing = TRAILING.exec(part)?.[0] ?? "";
    const address = part.slice(0, part.length - trailing.length);
    return (
      <Fragment key={index}>
        <a href={address} target="_blank" rel="noopener noreferrer">
          {address}
        </a>
        {trailing}
      </Fragment>
    );
  });
}

/** The instructions in `locale`, else the default (English) ones, else whichever were written,
 * with the language they are in. */
function instructionsFor(page: KeyPageData, locale: Locale): { lang: Locale; text: string } | null {
  const written = { en: page.key_instructions, gl: page.key_instructions_gl, es: page.key_instructions_es };
  for (const lang of [locale, "en", "gl", "es"] as const) {
    const text = written[lang];
    if (text) return { lang, text };
  }
  return null;
}

function headingFor(page: KeyPageData | null): string {
  return page ? t("key.heading", { product: page.name }) : t("key.headingPlain");
}

export function KeyPage({ code, onSent }: { code: string; onSent: (secret: string) => void }) {
  const [page, setPage] = useState<KeyPageData | null>(null);
  const [loadError, setLoadError] = useState<unknown>(null);

  useEffect(() => {
    loadKeyPage(code).then(setPage, setLoadError);
  }, [code]);

  useEffect(() => {
    document.title = headingFor(page);
  }, [page]);

  if (loadError instanceof PublicError && loadError.code === "product_unavailable") {
    return (
      <>
        <h1>{headingFor(null)}</h1>
        <p className="notice notice--info">{t("key.unavailable")}</p>
      </>
    );
  }
  if (loadError) {
    return (
      <>
        <h1>{headingFor(null)}</h1>
        <p className="notice notice--error" role="alert">
          {explain(loadError)}
        </p>
      </>
    );
  }
  if (!page) return <Loading label={t("key.loading")} />;
  const instructions = instructionsFor(page, currentLocale());
  return (
    <>
      <header className="apply-key-page__header">
        {page.logo_url && <ProductLogo name={page.name} url={page.logo_url} />}
        <h1>{headingFor(page)}</h1>
      </header>
      {page.description && <p className="apply-key-page__description">{page.description}</p>}
      {page.trial_minutes && <p className="apply-key-page__trial">{t("key.trial", { name: page.name, time: formatDuration(page.trial_minutes) })}</p>}
      {page.website_url && (
        <p className="apply-key-page__website">
          <a href={page.website_url} target="_blank" rel="noopener noreferrer">
            {t("key.website", { product: page.name })}
          </a>
        </p>
      )}
      {instructions && (
        <p className="apply-key-page__instructions" lang={instructions.lang}>
          {linkify(instructions.text)}
        </p>
      )}
      {page.sells_online && page.price && (
        <p className="apply-key-page__buy">
          <a className="button button--primary button--large" href={buyLink(page.code)}>
            {t("key.buy", { price: formatMoney(page.price) })}
          </a>
        </p>
      )}
      {page.accepts_applications ? (
        <section className="apply-key-page__form" aria-labelledby="apply-heading">
          <h2 id="apply-heading">{t("page.applyTitle")}</h2>
          <ApplyForm product={page.code} onSent={onSent} secondary={page.sells_online} />
        </section>
      ) : (
        !instructions && !page.sells_online && <p className="notice notice--info">{t("key.askSeller", { product: page.name })}</p>
      )}
    </>
  );
}
