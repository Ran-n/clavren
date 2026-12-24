// One licence as the detail page shows it: loaded once for its ID (with its product and customer),
// and replaced by the answer of every change made to it.

import { useEffect, useState } from "react";
import { get } from "../shared/api";
import type { Licence } from "../shared/types";
import { LICENCE_EXPAND } from "./licenceApi";

export function useLicenceDetail(id: string) {
  const [licence, setLicence] = useState<Licence | null>(null);
  const [error, setError] = useState<unknown>(null);

  useEffect(() => {
    get<Licence>(`/licences/${id}?expand=${LICENCE_EXPAND}`).then(setLicence, setError);
  }, [id]);

  return { licence, setLicence, error };
}
