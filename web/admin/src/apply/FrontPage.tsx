// The front page at `/`: every application someone can get a key for by themselves, each with its
// logo, name, one line and price, leading to its key page. Someone who comes from an application or
// its web page goes straight to that key page and never sees this one.

import { useEffect, useState } from "react";
import { Loading } from "../shared/components/Notice";
import { formatMoney, t } from "./i18n";
import { explain, keyPageLink, loadProducts, type ListedProduct, type Price } from "./publicApi";
import { ProductLogo } from "./ProductLogo";

function priceLabel(price: Price): string {
  return price.amount === 0 ? t("front.free") : t("front.price", { price: formatMoney(price) });
}

function Entry({ product }: { product: ListedProduct }) {
  return (
    <li>
      <a className="front-product" href={keyPageLink(product.code)}>
        <ProductLogo name={product.name} url={product.logo_url} />
        <span className="front-product__text">
          <span className="front-product__name">{product.name}</span>
          {product.description && <span className="front-product__description">{product.description}</span>}
        </span>
        {product.price && <span className="front-product__price">{priceLabel(product.price)}</span>}
      </a>
    </li>
  );
}

function Products() {
  const [products, setProducts] = useState<ListedProduct[] | null>(null);
  const [loadError, setLoadError] = useState<unknown>(null);
  useEffect(() => {
    loadProducts().then((answer) => setProducts(answer.products), setLoadError);
  }, []);

  if (loadError) {
    return (
      <p className="notice notice--error" role="alert">
        {explain(loadError)}
      </p>
    );
  }
  if (!products) return <Loading label={t("key.loading")} />;
  if (products.length === 0) return <p className="notice notice--info">{t("front.none")}</p>;
  return (
    <>
      <p className="front-intro">{t("front.choose")}</p>
      <ul className="front-products">
        {products.map((product) => (
          <Entry key={product.code} product={product} />
        ))}
      </ul>
    </>
  );
}

export function FrontPage() {
  useEffect(() => {
    document.title = t("key.headingPlain");
  }, []);
  return (
    <main className="apply">
      <h1>{t("key.headingPlain")}</h1>
      <Products />
    </main>
  );
}
