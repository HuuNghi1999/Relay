import {
  Archive,
  Inbox,
  Mail,
  MailOpen,
  ShieldAlert,
  ShieldCheck,
  Trash2,
  Undo2,
} from "lucide-react";
import type { ReactNode } from "react";
import { strings } from "../i18n/strings";
import type { ThreadAction } from "../ipc/mail";
import { Button } from "../ui/Button";
import { doing } from "./actions";
import type { Change, Target } from "./actions";
import { ChangeMenus } from "./ChangeMenus";

interface SelectionBarProps {
  targets: readonly Target[];
  busy: boolean;
  onChange: (change: Change) => void;
  onClear: () => void;
}

/** Actions for the selected rows, offering only what applies to some of them. */
export function SelectionBar({ targets, busy, onChange, onClear }: SelectionBarProps) {
  const some = (test: (t: Target) => boolean) => targets.some(test);
  const has = (t: Target, label: string) => t.labels.includes(label);
  const spam = some((t) => has(t, "SPAM"));
  const trashed = some((t) => has(t, "TRASH"));
  const ordinary = !spam && !trashed;

  const button = (action: ThreadAction, label: string, icon: ReactNode) => (
    <Button variant="ghost" icon={icon} disabled={busy} onClick={() => onChange(doing(action))}>
      {label}
    </Button>
  );

  return (
    <div className="rl-selection" role="toolbar" aria-label={strings.mail.selectionToolbar}>
      <span className="rl-body-sm" role="status">
        {strings.mail.selected(targets.length)}
      </span>
      {ordinary && some((t) => has(t, "INBOX"))
        ? button("archive", strings.mail.archive, <Archive size={16} />)
        : null}
      {ordinary && some((t) => !has(t, "INBOX"))
        ? button("move_to_inbox", strings.mail.moveToInbox, <Inbox size={16} />)
        : null}
      {some((t) => t.unread)
        ? button("mark_read", strings.mail.markRead, <MailOpen size={16} />)
        : null}
      {some((t) => !t.unread)
        ? button("mark_unread", strings.mail.markUnread, <Mail size={16} />)
        : null}
      {spam ? button("not_spam", strings.mail.notSpam, <ShieldCheck size={16} />) : null}
      {ordinary ? button("report_spam", strings.mail.reportSpam, <ShieldAlert size={16} />) : null}
      {trashed
        ? button("untrash", strings.mail.untrash, <Undo2 size={16} />)
        : button("trash", strings.mail.trash, <Trash2 size={16} />)}
      <ChangeMenus targets={targets} disabled={busy} onChange={onChange} />
      <Button variant="ghost" disabled={busy} onClick={onClear}>
        {strings.mail.clearSelection}
      </Button>
    </div>
  );
}
