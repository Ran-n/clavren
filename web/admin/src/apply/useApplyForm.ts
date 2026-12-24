// The application form's load and sending: the form's products, what the applicant typed (in
// useApplyFields), and sending the application. Works on the public API only: nothing from the
// dashboard's session.

import { useEffect, useState, type FormEvent } from "react";
import { loadForm, sendApplication, type Form } from "./publicApi";
import { useApplyFields } from "./useApplyFields";

export function useApplyForm(fixed: string | undefined, onSent: (secret: string) => void) {
  const fields = useApplyFields(fixed);
  const { name, email, message, answer } = fields;
  const [form, setForm] = useState<Form | null>(null);
  const [loadError, setLoadError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);

  useEffect(() => {
    loadForm().then(setForm, setLoadError);
  }, []);

  // the product picked, else the first one the form offers (the only one, when there is one)
  const chosen = form?.products.some((option) => option.code === fields.product) ? fields.product : (form?.products[0]?.code ?? "");
  const description = form?.products.find((option) => option.code === chosen)?.description;
  const needsCheck = form !== null && form.turnstile_site_key !== null && answer === null;

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const sent = await sendApplication({ product: chosen, name, email, message, turnstileToken: answer });
      onSent(sent.secret);
    } catch (failure) {
      setError(failure);
      fields.newCheck();
    } finally {
      setBusy(false);
    }
  }

  return { ...fields, form, loadError, busy, error, chosen, description, needsCheck, submit };
}

export type ApplyFormView = ReturnType<typeof useApplyForm>;
