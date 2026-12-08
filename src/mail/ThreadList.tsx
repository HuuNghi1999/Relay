import { Star } from "lucide-react";
import { AccountDot } from "../accounts/AccountDot";
import type { AccountSummary } from "../ipc/accounts";
import { strings } from "../i18n/strings";
import type { MailThreadSummary } from "../ipc/mail";
import { listDate } from "./format";

interface ThreadListProps {
  threads: readonly MailThreadSummary[];
  accounts: readonly AccountSummary[];
  /** True in All Inboxes: every row must say which account it belongs to. */
  showAccount: boolean;
  onOpen: (thread: MailThreadSummary) => void;
}

export function ThreadList({ threads, accounts, showAccount, onOpen }: ThreadListProps) {
  return (
    <ul className="rl-threads">
      {threads.map((t) => {
        const account = accounts.find((a) => a.id === t.accountId);
        return (
          <li key={`${t.accountId}:${t.id}`}>
            <button
              type="button"
              className={`rl-thread ${t.unread ? "rl-thread--unread" : ""}`}
              onClick={() => onOpen(t)}
            >
              <span className="rl-thread__marks">
                <Star
                  size={15}
                  className={t.starred ? "rl-star" : "rl-star rl-star--off"}
                  aria-label={t.starred ? strings.mail.starred : undefined}
                  aria-hidden={t.starred ? undefined : true}
                />
                <span className="rl-thread__dot" aria-hidden="true" />
                {t.unread ? (
                  <span className="rl-visually-hidden">{strings.mail.unread}</span>
                ) : null}
              </span>
              <span className="rl-thread__sender">
                {t.senders.join(", ")}
                {t.messageCount > 1 ? <span className="rl-muted"> {t.messageCount}</span> : null}
              </span>
              <span className="rl-thread__text">
                {showAccount && account ? (
                  <span className="rl-chip rl-chip--account" title={account.email}>
                    <AccountDot accountId={account.id} />
                    <span className="rl-chip__text">{account.email}</span>
                  </span>
                ) : null}
                <span className="rl-thread__subject">{t.subject || strings.mail.noSubject}</span>
                <span className="rl-muted"> — {t.snippet}</span>
              </span>
              <span className="rl-mono-sm rl-thread__date">{listDate(t.dateMs)}</span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
