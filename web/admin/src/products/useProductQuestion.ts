// The question a product's row is asking (deactivate, delete, a lower offline limit, a shorter or
// removed trial, or stop selling online): the deletes' licence count is looked up first, and only
// the latest question about a product stands.

import { useRef, useState } from "react";
import { api, get } from "../shared/api";
import type { Product } from "../shared/types";
import { useOpenQuestion } from "../shared/useOpenQuestion";
import { trialQuestion, type Pending, type Usage } from "./productQuestions";
import type { useProductSaves } from "./useProductSaves";

type Deps = {
  save: ReturnType<typeof useProductSaves>["save"];
  reload: () => void;
  setError: (error: unknown) => void;
};

/** The changes that save at once or put a question up first. */
function changes({ save, setError, show }: Pick<Deps, "save" | "setError"> & { show: (question: Pending) => void }) {
  return {
    /** More days only give users more time, so they save at once; fewer ask first. */
    async setOfflineDays(product: Product, days: number) {
      setError(null);
      if (days >= product.offline_days) return save(product, "offline_days", days);
      show({ id: product.id, action: "offline", days });
    },
    /** A longer trial, or a new one, saves at once; a shorter one or none asks first. */
    async setTrial(product: Product, minutes: number | null) {
      setError(null);
      const question = trialQuestion(product, minutes);
      if (!question) return save(product, "trial_minutes", minutes);
      show(question);
    },
    askStopSelling(product: Product) {
      setError(null);
      show({ id: product.id, action: "stop_selling" });
    },
  };
}

export function useProductQuestion({ save, reload, setError }: Deps) {
  const { open: pending, show: setPending, answer } = useOpenQuestion<NonNullable<Pending>>(setError);
  // which question about a product is the latest, so a slow answer about another one is dropped
  const asked = useRef(0);
  /** The product whose licences the server is counting, before its delete warning shows. */
  const [counting, setCounting] = useState<string | null>(null);

  /** Puts a question up: it is now the latest one. */
  function show(question: Pending) {
    asked.current += 1;
    setCounting(null); // a count still running was for a question that no longer stands
    setPending(question);
  }
  const { setOfflineDays, setTrial, askStopSelling } = changes({ save, setError, show });

  /** A delete is counted by the server first; without the count there is no warning to show. */
  async function ask(product: Product, action: "deactivate" | "delete") {
    setError(null);
    if (action === "deactivate") return show({ id: product.id, action });
    const asking = ++asked.current;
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

  const confirm = (product: Product, question: NonNullable<Pending>) =>
    answer(async () => {
      if (question.action === "deactivate") await save(product, "is_active", false);
      else if (question.action === "offline") await save(product, "offline_days", question.days);
      else if (question.action === "shorten_trial") await save(product, "trial_minutes", question.minutes);
      else if (question.action === "stop_trial") await save(product, "trial_minutes", null);
      else if (question.action === "stop_selling") await save(product, "sells_online", false);
      else {
        await api("DELETE", `/products/${product.id}`);
        reload();
      }
    });

  return { pending, counting, ask, askStopSelling, setOfflineDays, setTrial, confirm, cancel: () => setPending(null) };
}

export type ProductQuestionView = ReturnType<typeof useProductQuestion>;
