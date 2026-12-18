import { Star } from "lucide-react";
import { useId } from "react";
import { AccountDot } from "../accounts/AccountDot";
import type { AccountSummary } from "../ipc/accounts";
import { strings } from "../i18n/strings";
import type { MailThreadSummary } from "../ipc/mail";
import { rowKey } from "./actions";
import { listDate } from "./format";

/** What rows can do besides opening. */
export interface RowControls {
  selected: ReadonlySet<string>;
  /** A change is in progress. */
  busy: boolean;
  onSelect: (threads: MailThreadSummary[], selected: boolean) => void;
  onStar: (thread: MailThreadSummary) => void;
}

interface ThreadListProps extends RowControls {
  threads: readonly MailThreadSummary[];
  accounts: readonly AccountSummary[];
  /** True in All Inboxes: every row must say which account it belongs to. */
  showAccount: boolean;
  onOpen: (thread: MailThreadSummary) => void;
}

export function ThreadList({
  threads,
  accounts,
  showAccount,
  onOpen,
  selected,
  busy,
  onSelect,
  onStar,
}: ThreadListProps) {
  const prefix = useId();
  const chosen = threads.filter((t) => selected.has(rowKey(t))).length;

  return (
    <>
      <label className="rl-select-all rl-body-sm rl-muted">
        <input
          type="checkbox"
          checked={chosen === threads.length}
          ref={(input) => {
            if (input) input.indeterminate = chosen > 0 && chosen < threads.length;
          }}
          onChange={(e) => onSelect([...threads], e.target.checked)}
        />
        {strings.mail.selectAll}
      </label>
      <ul className="rl-threads">
        {threads.map((t) => {
          const account = accounts.find((a) => a.id === t.accountId);
          const key = rowKey(t);
          const subjectId = `${prefix}${key}`;
          const picked = selected.has(key);
          return (
            <li
              key={key}
              className={[
                "rl-thread",
                t.unread ? "rl-thread--unread" : "",
                picked ? "rl-thread--selected" : "",
              ].join(" ")}
            >
              <input
                type="checkbox"
                data-select
                className="rl-thread__select"
                aria-label={strings.mail.select}
                aria-describedby={subjectId}
                checked={picked}
                onChange={(e) => onSelect([t], e.target.checked)}
              />
              <button
                type="button"
                data-star
                className="rl-thread__star"
                aria-label={t.starred ? strings.mail.unstar : strings.mail.star}
                aria-describedby={subjectId}
                title={t.starred ? strings.mail.unstar : strings.mail.star}
                disabled={busy}
                onClick={() => onStar(t)}
              >
                <Star
                  size={15}
                  className={t.starred ? "rl-star" : "rl-star rl-star--off"}
                  aria-hidden="true"
                />
              </button>
              <button type="button" data-row className="rl-thread__open" onClick={() => onOpen(t)}>
                <span className="rl-thread__marks">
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
                  <span id={subjectId} className="rl-thread__subject">
                    {t.subject || strings.mail.noSubject}
                  </span>
                  <span className="rl-muted"> — {t.snippet}</span>
                </span>
                <span className="rl-mono-sm rl-thread__date">{listDate(t.dateMs)}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </>
  );
}
