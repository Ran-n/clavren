// The inline confirmation a destructive action turns into: what will happen in plain words, an
// optional reason, a red Confirm and Cancel. Escape cancels. No dialogs. For the gravest actions,
// `confirmWord` must be typed before Confirm is enabled; with `acknowledge`, a box must be ticked.
// It opens with the keyboard on the reason, the word or the tick, else on Cancel: never on Confirm,
// so pressing Enter twice on a destructive button doesn't go through with it. When it closes, the
// keyboard goes back to where the strip was.

import type { ReactNode } from "react";
import { Button } from "./Button";
import { useConfirmStrip } from "./useConfirmStrip";

type Props = {
  message: ReactNode;
  confirmLabel: string;
  withReason?: boolean;
  /** Confirm stays disabled until this is typed exactly. */
  confirmWord?: string;
  /** Confirm stays disabled until this box is ticked. */
  acknowledge?: ReactNode;
  onConfirm: (reason: string | null) => Promise<void>;
  onCancel: () => void;
};

export function ConfirmStrip({ message, confirmLabel, withReason, confirmWord, acknowledge, onConfirm, onCancel }: Props) {
  const strip = useConfirmStrip({ confirmLabel, confirmWord, acknowledge, onConfirm, onCancel });
  const { reason, typed, ticked, untyped, withTick, unticked, busy, error } = strip;

  return (
    <div ref={strip.strip} className="confirm-strip" role="group" aria-label={confirmLabel} onKeyDown={strip.onKeyDown}>
      <p className="confirm-strip__message">{message}</p>
      {withReason && (
        <input
          className="confirm-strip__reason"
          aria-label="Reason (optional)"
          placeholder="Reason (optional)"
          value={reason}
          maxLength={500}
          onChange={(event) => strip.setReason(event.target.value)}
          autoFocus
        />
      )}
      {confirmWord !== undefined && (
        <label className="confirm-strip__word">
          <span>
            Type <code>{confirmWord}</code> to confirm
          </span>
          <input value={typed} autoComplete="off" spellCheck={false} onChange={(event) => strip.setTyped(event.target.value)} autoFocus={!withReason} />
        </label>
      )}
      {withTick && (
        <label className="confirm-strip__tick">
          {/* focused first, as Confirm can't take focus while disabled: Escape must still cancel */}
          <input
            type="checkbox"
            checked={ticked}
            onChange={(event) => strip.setTicked(event.target.checked)}
            autoFocus={!withReason && confirmWord === undefined}
          />
          <span>{acknowledge}</span>
        </label>
      )}
      <span className="confirm-strip__actions">
        <Button
          variant="danger"
          size="small"
          busy={busy}
          disabledReason={untyped ? `Type ${confirmWord} to confirm` : unticked ? "Tick the box above to confirm" : null}
          onClick={() => void strip.confirm()}
        >
          {confirmLabel}
        </Button>
        <Button size="small" onClick={onCancel} disabled={busy} autoFocus={!withReason && confirmWord === undefined && !withTick}>
          Cancel
        </Button>
      </span>
      {error && (
        <p className="confirm-strip__error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
