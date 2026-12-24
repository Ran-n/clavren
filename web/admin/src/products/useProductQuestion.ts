// The question a product's row is asking (deactivate, delete, a lower offline limit, or stop
// selling online): the deletes' licence count is looked up first, and only the latest question
// about a product stands.

import { useRef, useState } from "react";
import { api, get } from "../shared/api";
import type { Product } from "../shared/types";
import { type Pending, type Usage } from "./productQuestions";
import type { useProductSaves } from "./useProductSaves";

type Deps = {
  save: ReturnType<typeof useProductSaves>["save"];
  reload: () => void;
  setError: (error: unknown) => void;
};

export function useProductQuestion({ save, reload, setError }: Deps) {
  const [pending, setPending] = useState<Pending>(null);
  // which question about a product is the latest, so a slow answer about another one is dropped
  const asked = useRef(0);
  /** The product whose licences the server is counting, before its delete warning shows. */
  const [counting, setCounting] = useState<string | null>(null);

  /** More days only give users more time, so they save at once; fewer ask first. */
  async function setOfflineDays(product: Product, days: number) {
    setError(null);
    if (days >= product.offline_days) return save(product, "offline_days", days);
    asked.current += 1;
    setPending({ id: product.id, action: "offline", days });
  }

  function askStopSelling(product: Product) {
    setError(null);
    asked.current += 1;
    setPending({ id: product.id, action: "stop_selling" });
  }

  /** A delete is counted by the server first; without the count there is no warning to show. */
  async function ask(product: Product, action: "deactivate" | "delete") {
    setError(null);
    const asking = ++asked.current;
    if (action === "deactivate") return setPending({ id: product.id, action });
    setCounting(product.id);
    try {
      const usage = await get<Usage>(`/products/${product.id}/usage`);
      // another product was picked meanwhile: its question stands
      if (asking === asked.current) setPending({ id: product.id, action, usage });
    } catch (failure) {
      if (asking !== asked.current) return;
      setPending(null);
      setError(failure);
    } finally {
      if (asking === asked.current) setCounting(null);
    }
  }

  async function confirm(product: Product, question: NonNullable<Pending>) {
    if (question.action === "deactivate") await save(product, "is_active", false);
    else if (question.action === "offline") await save(product, "offline_days", question.days);
    else if (question.action === "stop_selling") await save(product, "sells_online", false);
    else {
      await api("DELETE", `/products/${product.id}`);
      reload();
    }
    setPending(null);
  }

  return { pending, counting, ask, askStopSelling, setOfflineDays, confirm, cancel: () => setPending(null) };
}

export type ProductQuestionView = ReturnType<typeof useProductQuestion>;
