// The products table: one row per product, with the new-product row first while it is open, and a
// row's question (deactivate, delete, limit, trial, stop selling) opened below it.

import { DataTable } from "../shared/components/DataTable";
import { usePaymentMethods } from "../shared/overviewFacts";
import type { PagedList } from "../shared/paging";
import type { Product } from "../shared/types";
import { columns } from "./columns";
import { NewProductRow } from "./NewProductRow";
import { ProductQuestionStrip } from "./ProductQuestionStrip";
import type { ProductQuestionView } from "./useProductQuestion";
import type { useNewProduct } from "./useNewProduct";
import type { useProductSaves } from "./useProductSaves";

type Props = {
  paged: PagedList<Product>;
  saves: ReturnType<typeof useProductSaves>;
  question: ProductQuestionView;
  newProduct: ReturnType<typeof useNewProduct>;
};

export function ProductsTable({ paged, saves, question, newProduct }: Props) {
  const { save, saveLogo, setActive, setApplications, startSelling } = saves;
  const { pending, counting } = question;
  const paymentMethods = usePaymentMethods();
  const shown = columns({
    save,
    setActive,
    ask: (product, action) => void question.ask(product, action),
    setApplications,
    setOfflineDays: question.setOfflineDays,
    setTrial: question.setTrial,
    setPrice: (product, price) => save(product, "price", price),
    setLogo: saveLogo,
    selling: { paymentMethods, start: startSelling, askStop: question.askStopSelling },
    counting,
  });
  return (
    <DataTable
      label="Products"
      rows={paged.rows}
      columns={shown}
      rowKey={(product) => product.id}
      loading={paged.loading}
      error={paged.error}
      firstRow={newProduct.adding ? <NewProductRow onCreated={newProduct.onCreated} onCancel={newProduct.cancel} /> : null}
      // a row without a question gives no extra row at all: DataTable adds one for any element
      below={(product) => (pending?.id === product.id ? <ProductQuestionStrip product={product} pending={pending} question={question} /> : null)}
      empty="No products yet: add the first one above."
    />
  );
}
