import { CircleAlert, CircleCheck, Send, TriangleAlert, X } from "lucide-react";
import { strings } from "../i18n/strings";
import { Button } from "../ui/Button";
import type { Outbox } from "./draft";

interface OutboxBarProps {
  outbox: Outbox;
  onReopen: () => void;
  /** Only for the confirmation: nothing unsent can be closed from here. */
  onDismiss: () => void;
  emailOf: (accountId: number) => string;
}

const ICONS = {
  waiting: Send,
  sending: Send,
  sent: CircleCheck,
  failed: CircleAlert,
  unknown: TriangleAlert,
};

/** What is happening to the message the user chose to send. */
export function OutboxBar({ outbox, onReopen, onDismiss, emailOf }: OutboxBarProps) {
  const Icon = ICONS[outbox.status];

  const text = () => {
    switch (outbox.status) {
      case "waiting":
        return strings.compose.sendingIn(outbox.secondsLeft, emailOf(outbox.draft.accountId));
      case "sending":
        return strings.compose.sending;
      case "sent":
        return strings.compose.sent;
      case "failed": {
        const lead = outbox.draft.mayHaveSent
          ? strings.compose.mayHaveSent
          : strings.compose.notSent;
        return `${lead} ${outbox.message}`;
      }
      case "unknown":
        return strings.compose.unknown;
    }
  };

  return (
    <div
      className={`rl-outbox rl-outbox--${outbox.status}`}
      role={outbox.status === "failed" ? "alert" : "status"}
    >
      <div className="rl-outbox__row">
        <Icon className="rl-outbox__icon" size={18} aria-hidden="true" />
        <span className="rl-outbox__text rl-body-md">{text()}</span>
        {outbox.status === "waiting" ? (
          <button type="button" className="rl-outbox__undo rl-label-lg" onClick={onReopen}>
            {strings.mail.undo}
          </button>
        ) : null}
        {outbox.status === "sent" ? (
          <button
            type="button"
            className="rl-outbox__close"
            aria-label={strings.compose.dismiss}
            onClick={onDismiss}
          >
            <X size={16} aria-hidden="true" />
          </button>
        ) : null}
        {/* Discarding goes through the message itself, so one click never loses it. */}
        {outbox.status === "failed" || outbox.status === "unknown" ? (
          <Button onClick={onReopen}>{strings.compose.openMessage}</Button>
        ) : null}
      </div>
      {outbox.status === "waiting" ? (
        <div
          className="rl-outbox__progress"
          aria-hidden="true"
          style={{ width: `${(outbox.secondsLeft / outbox.delaySeconds) * 100}%` }}
        />
      ) : null}
    </div>
  );
}
