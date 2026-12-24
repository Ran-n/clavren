// A product's buy page at `/buy?product=<code>`: how many keys (1 to 10) with the live total, who
// sells and charges, and Pay with card, which leaves for the payment provider's page. A product
// that doesn't sell online reads "This product can't be bought online.".

import { useEffect } from "react";
import { Button } from "../shared/components/Button";
import { Loading } from "../shared/components/Notice";
import { formatMoney, t } from "./i18n";
import { explain, PublicError, type KeyPage, type Price } from "./publicApi";
import { MAX_KEYS, MIN_KEYS, StorageRefused, useBuyForm, type BuyFormView } from "./useBuyForm";

function headingFor(product: KeyPage | null): string {
  return product ? t("buy.heading", { product: product.name }) : t("buy.headingPlain");
}

/** Why paying failed, in the buyer's words. */
function payFailure(error: unknown): string {
  if (error instanceof StorageRefused) return t("buy.noStorage");
  if (error instanceof PublicError && error.code === "product_unavailable") return t("buy.unavailable");
  return explain(error);
}

function Total({ count, price }: { count: number | null; price: Price }) {
  if (count === null) return <p className="field__help">{t("buy.quantityRange", { min: MIN_KEYS, max: MAX_KEYS })}</p>;
  const total = { amount: price.amount * count, currency: price.currency };
  return (
    <p className="buy-total" aria-live="polite">
      {t("buy.total", { count, price: formatMoney(price), total: formatMoney(total) })}
    </p>
  );
}

function Quantity({ view }: { view: BuyFormView }) {
  return (
    <div className="field">
      <label className="field__label" htmlFor="buy-quantity">
        {t("buy.quantity")}
      </label>
      <span className="buy-quantity">
        <Button aria-label={t("buy.fewer")} disabled={view.count !== null && view.count <= MIN_KEYS} onClick={() => view.step(-1)}>
          −
        </Button>
        <input id="buy-quantity" type="number" inputMode="numeric" min={MIN_KEYS} max={MAX_KEYS} value={view.quantity} onChange={(event) => view.setQuantity(event.target.value)} />
        <Button aria-label={t("buy.more")} disabled={view.count !== null && view.count >= MAX_KEYS} onClick={() => view.step(1)}>
          +
        </Button>
      </span>
    </div>
  );
}

function Offer({ product, price, view }: { product: KeyPage; price: Price; view: BuyFormView }) {
  return (
    <form
      className="apply-form"
      onSubmit={(event) => {
        event.preventDefault();
        void view.pay();
      }}
    >
      {product.description && <p className="apply-key-page__description">{product.description}</p>}
      <Quantity view={view} />
      <Total count={view.count} price={price} />
      <div className="buy-notes field__help">
        <p>
          {t("buy.taxIncluded")} {t("buy.oneComputer")}
        </p>
        <p>{t("buy.seller")}</p>
      </div>
      {view.payError !== null && (
        <p className="notice notice--error" role="alert">
          {payFailure(view.payError)}
        </p>
      )}
      <Button type="submit" variant="primary" size="large" busy={view.paying} disabledReason={view.count === null ? t("buy.quantityRange", { min: MIN_KEYS, max: MAX_KEYS }) : null}>
        {t("buy.pay")}
      </Button>
    </form>
  );
}

export function BuyPage({ code }: { code: string }) {
  const view = useBuyForm(code);
  const { product, loadError } = view;
  useEffect(() => {
    document.title = headingFor(product);
  }, [product]);

  const unavailable = (loadError instanceof PublicError && loadError.code === "product_unavailable") || (product !== null && (!product.sells_online || !product.price));
  if (unavailable) {
    return (
      <>
        <h1>{headingFor(null)}</h1>
        <p className="notice notice--info">{t("buy.unavailable")}</p>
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
  if (!product?.price) return <Loading label={t("key.loading")} />;
  return (
    <>
      <h1>{headingFor(product)}</h1>
      <Offer product={product} price={product.price} view={view} />
    </>
  );
}
