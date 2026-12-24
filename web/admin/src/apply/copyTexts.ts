// What the copy buttons on the public pages say, in the page's language.

import type { CopyTexts } from "../shared/components/Copy";
import { t } from "./i18n";

export const copyTexts: CopyTexts = {
  get copied() {
    return t("copy.copied");
  },
  // as the dashboard's copyFailure: the browser refused, or it only copies on HTTPS
  failure: (failure: unknown) => {
    if (!navigator.clipboard) return t("copy.insecure");
    return t(failure instanceof DOMException ? "copy.denied" : "error.unexpected");
  },
};
