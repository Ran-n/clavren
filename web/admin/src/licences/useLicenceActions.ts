// The licence's own actions: reset and revoke (answered with the licence), delete (back to the
// list), and the message to copy. Each change reloads the activation history below.

import { useState, type Dispatch, type SetStateAction } from "react";
import { api } from "../shared/api";
import { useOnPage } from "../shared/lateFailures";
import { navigate } from "../shared/router";
import type { Licence } from "../shared/types";
import { useOpenQuestion } from "../shared/useOpenQuestion";
import { DELETED_NOTICE, LICENCE_EXPAND } from "./licenceApi";

export type Action = "reset" | "revoke" | "delete";

export function useLicenceActions(id: string, setLicence: Dispatch<SetStateAction<Licence | null>>) {
  const { open: action, show: setAction, answer } = useOpenQuestion<Action>();
  const [history, setHistory] = useState(0);
  const onPage = useOnPage();

  const act = (kind: "reset" | "revoke", reason: string | null) =>
    answer(async () => {
      const body = kind === "revoke" ? { reason: reason ?? undefined } : undefined;
      setLicence(await api<Licence>("POST", `/licences/${id}/${kind}?expand=${LICENCE_EXPAND}`, body));
      setHistory((value) => value + 1);
    });

  async function remove() {
    await api("DELETE", `/licences/${id}`);
    if (onPage.current) navigate(`/licences?${DELETED_NOTICE}`);
  }

  const copyMessage = () => api<{ message: string }>("POST", `/licences/${id}/message`, {}).then((answer) => answer.message);

  return { action, setAction, history, act, remove, copyMessage };
}

export type LicenceActionsView = ReturnType<typeof useLicenceActions>;
