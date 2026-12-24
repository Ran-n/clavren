// How a purchase went, from its private page (`/buy/status#<secret>`): waiting for the payment
// (asked again by itself, and on Check again), paid with each key and Copy (and Copy all for
// several), ended unpaid, or refunded (its keys revoked).

import { Button } from "../shared/components/Button";
import { CopyButton } from "../shared/components/Copy";
import { Loading } from "../shared/components/Notice";
import { copyTexts } from "./copyTexts";
import { formatMoment, t } from "./i18n";
import { explain, type Purchase } from "./publicApi";
import { usePurchaseStatus } from "./usePurchaseStatus";

function Keys({ keys }: { keys: string[] }) {
  return (
    <div className="apply-key">
      <p className="notice notice--success" role="status">
        {keys.length === 1 ? t("purchase.paidOne") : t("purchase.paidMany", { count: keys.length })}
      </p>
      {keys.map((key) => (
        <p key={key} className="apply-key__row">
          <code className="key">{key}</code>
          <CopyButton label={t("purchase.copyKey")} texts={copyTexts} text={() => Promise.resolve(key)} />
        </p>
      ))}
      {keys.length > 1 && (
        <p className="apply-key__row">
          <CopyButton size="normal" label={t("purchase.copyAll")} texts={copyTexts} text={() => Promise.resolve(keys.join("\n"))} />
        </p>
      )}
      <p className="field__help">
        {t("buy.oneComputer")} {t("purchase.bookmark")}
      </p>
    </div>
  );
}

function Outcome({ purchase }: { purchase: Purchase }) {
  switch (purchase.status) {
    case "pending":
      return (
        <p className="notice notice--info" role="status">
          {t("purchase.pending")}
        </p>
      );
    case "paid":
      if (purchase.keys.length === 0) {
        return (
          <p className="notice notice--warning" role="status">
            {t("purchase.noKeys")}
          </p>
        );
      }
      return <Keys keys={purchase.keys} />;
    case "ended":
      return (
        <p className="notice notice--warning" role="status">
          {t("purchase.ended")}
        </p>
      );
    case "refunded":
      return (
        <p className="notice notice--warning" role="status">
          {t("purchase.refunded")}
        </p>
      );
    default:
      return (
        <p className="notice notice--info" role="status">
          {t("purchase.changed")}
        </p>
      );
  }
}

export function PurchaseStatusView({ secret }: { secret: string }) {
  const { purchase, error, busy, ask, waiting } = usePurchaseStatus(secret);
  return (
    <div className="apply-status">
      {error !== null && (
        <p className="notice notice--error" role="alert">
          {explain(error)}
        </p>
      )}
      {!purchase && !error && <Loading label={t("purchase.looking")} />}
      {purchase && (
        <>
          <Outcome purchase={purchase} />
          <p className="field__help">
            {purchase.paid_at
              ? t("purchase.paidAt", { date: formatMoment(purchase.created_at), paid: formatMoment(purchase.paid_at) })
              : t("purchase.startedAt", { date: formatMoment(purchase.created_at) })}
          </p>
        </>
      )}
      {(waiting || error !== null) && (
        <Button busy={busy} onClick={() => void ask()}>
          {t("status.checkAgain")}
        </Button>
      )}
    </div>
  );
}
