// The application form's typed fields and the human check's answer. A product fixed by the key page
// is not changed here.

import { useCallback, useState } from "react";

export function useApplyFields(fixed: string | undefined) {
  const [product, setProduct] = useState(fixed ?? "");
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [message, setMessage] = useState("");
  const [answer, setAnswer] = useState<string | null>(null);
  const [round, setRound] = useState(0);
  const onAnswer = useCallback((value: string | null) => setAnswer(value), []);
  /** A Turnstile answer works once: a new try needs a new check. */
  const newCheck = () => setRound((value) => value + 1);

  return { product, setProduct, name, setName, email, setEmail, message, setMessage, answer, onAnswer, round, newCheck };
}
