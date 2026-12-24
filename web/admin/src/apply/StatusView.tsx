// How an application went, from its private link (`/apply/status#<secret>`): waiting (asked
// again every two minutes, and on Check again), approved with its key and Copy, rejected with the
// administrator's reason, or withdrawn.

import { Button } from "../shared/components/Button";
import { CopyButton } from "../shared/components/Copy";
import { Loading } from "../shared/components/Notice";
import { copyTexts } from "./copyTexts";
import { formatDay, formatMoment, t } from "./i18n";
import { explain, statusLink, type Status } from "./publicApi";
import { useApplicationStatus } from "./useApplicationStatus";

function Outcome({ status }: { status: Status }) {
  switch (status.status) {
    case "pending":
      return (
        <p className="notice notice--info" role="status">
          {t("status.pending")}
        </p>
      );
    case "approved":
      return (
        <div className="apply-key">
          <p className="notice notice--success" role="status">
            {t("status.approved")}
          </p>
          <p className="apply-key__row">
            <code className="key">{status.key}</code>
            <CopyButton label={t("status.copyKey")} texts={copyTexts} text={() => Promise.resolve(status.key ?? "")} />
          </p>
          <p className="field__help">
            {status.licence_expires_at ? t("status.until", { date: formatDay(status.licence_expires_at) }) : t("status.noExpiry")}{" "}
            {t("status.oneComputer")}
          </p>
        </div>
      );
    case "rejected":
      return (
        <div className="notice notice--warning" role="status">
          <p>{t("status.rejected")}</p>
          {status.reason && <p className="apply-reason">“{status.reason}”</p>}
        </div>
      );
    case "withdrawn":
      return (
        <p className="notice notice--warning" role="status">
          {t("status.withdrawn")}
        </p>
      );
  }
}

export function StatusView({ secret, justSent }: { secret: string; justSent: boolean }) {
  const { status, error, busy, ask, waiting } = useApplicationStatus(secret);

  return (
    <div className="apply-status">
      {justSent && (
        <div className="notice notice--success" role="status">
          <p>{t("status.sent")}</p>
          <p className="apply-key__row">
            <CopyButton size="normal" label={t("status.copyLink")} texts={copyTexts} text={() => Promise.resolve(statusLink(secret))} />
          </p>
        </div>
      )}
      {error !== null && (
        <p className="notice notice--error" role="alert">
          {explain(error)}
        </p>
      )}
      {!status && !error && <Loading label={t("status.looking")} />}
      {status && (
        <>
          <Outcome status={status} />
          <p className="field__help">
            {status.decided_at
              ? t("status.sentAndDecided", { sent: formatMoment(status.created_at), decided: formatMoment(status.decided_at) })
              : t("status.sentAt", { sent: formatMoment(status.created_at) })}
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
