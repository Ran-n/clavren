// The application form: product (picked here, or fixed by the product's key page), name, email,
// an optional message, and the human check when the server has one. Once sent, the page moves to the
// application's private status link.

import { Button } from "../shared/components/Button";
import { Loading } from "../shared/components/Notice";
import { t } from "./i18n";
import { explain, type Form } from "./publicApi";
import { Turnstile } from "./Turnstile";
import { useApplyForm, type ApplyFormView } from "./useApplyForm";

/** The product line: a picker over the products that take applications, or the one product's name. */
function ProductChoice({ view, products }: { view: ApplyFormView; products: Form["products"] }) {
  const first = products[0];
  if (!first) return null;
  return (
    <div className="apply-form__product">
      {products.length > 1 ? (
        <label className="field">
          <span className="field__label">{t("form.product")}</span>
          <select value={view.chosen} onChange={(event) => view.setProduct(event.target.value)}>
            {products.map((option) => (
              <option key={option.code} value={option.code}>
                {option.name}
              </option>
            ))}
          </select>
        </label>
      ) : (
        <p className="apply-form__name">{first.name}</p>
      )}
      {view.description && <p className="field__help">{view.description}</p>}
    </div>
  );
}

type Props = {
  /** Fixes the product (the key page shows its name and description itself); without it the form
   * offers a picker over the products that take applications. */
  product?: string;
  onSent: (secret: string) => void;
  /** Sending is the page's second action (Buy a key is the first): a normal button, not a large
   * primary one. */
  secondary?: boolean;
};

export function ApplyForm({ product: fixed, onSent, secondary = false }: Props) {
  const view = useApplyForm(fixed, onSent);
  const { form, loadError, name, setName, email, setEmail, message, setMessage, round, busy, error, needsCheck } = view;

  if (loadError) return <p className="notice notice--error" role="alert">{explain(loadError)}</p>;
  if (!form) return <Loading label={t("form.loading")} />;
  if (fixed !== undefined && !form.products.some((option) => option.code === fixed)) {
    // its applications closed between loading the key page and the form
    return <p className="notice notice--info">{t("form.productClosed")}</p>;
  }
  if (form.products.length === 0) {
    return <p className="notice notice--info">{t("form.noProducts")}</p>;
  }

  return (
    <form className="apply-form" onSubmit={(event) => void view.submit(event)}>
      {fixed === undefined && <ProductChoice view={view} products={form.products} />}
      <label className="field">
        <span className="field__label">{t("form.name")}</span>
        <input value={name} maxLength={200} autoComplete="name" required onChange={(event) => setName(event.target.value)} />
      </label>
      <label className="field">
        <span className="field__label">{t("form.email")}</span>
        <input type="email" value={email} maxLength={320} autoComplete="email" required onChange={(event) => setEmail(event.target.value)} />
      </label>
      <label className="field">
        <span className="field__label">{t("form.message")}</span>
        <textarea value={message} maxLength={2000} rows={4} placeholder={t("form.messagePlaceholder")} onChange={(event) => setMessage(event.target.value)} />
      </label>
      {form.turnstile_site_key && <Turnstile siteKey={form.turnstile_site_key} onAnswer={view.onAnswer} round={round} />}
      {error !== null && (
        <p className="notice notice--error" role="alert">
          {explain(error)}
        </p>
      )}
      <Button type="submit" variant={secondary ? "secondary" : "primary"} size={secondary ? "normal" : "large"} busy={busy} disabledReason={needsCheck ? t("form.completeCheck") : null}>
        {t("form.send")}
      </Button>
      <p className="field__help">{t("form.privacy")}</p>
    </form>
  );
}
