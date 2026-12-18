import { FolderInput, Tag } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { strings } from "../i18n/strings";
import { mailInfo } from "../ipc/mail";
import type { MailInfo } from "../ipc/mail";
import { visibleCategories } from "../settings/categories";
import { useInboxSettings } from "../settings/InboxSettingsProvider";
import { Button } from "../ui/Button";
import { categoryOf } from "./actions";
import type { Change, Target } from "./actions";

interface MenuProps {
  label: string;
  icon: ReactNode;
  disabled: boolean;
  children: (close: () => void) => ReactNode;
}

function Menu({ label, icon, disabled, children }: MenuProps) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const outside = (e: MouseEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", outside);
    return () => document.removeEventListener("mousedown", outside);
  }, [open]);

  return (
    <div
      ref={box}
      className="rl-menu"
      onKeyDown={(e) => {
        if (e.key !== "Escape" || !open) return;
        // Closing the menu must not also clear the selection behind it.
        e.preventDefault();
        setOpen(false);
      }}
    >
      <Button
        variant="ghost"
        icon={icon}
        disabled={disabled}
        aria-expanded={open}
        onClick={() => setOpen((value) => !value)}
      >
        {label}
      </Button>
      {open ? (
        <div className="rl-menu__panel rl-body-sm" role="group" aria-label={label}>
          {children(() => setOpen(false))}
        </div>
      ) : null}
    </div>
  );
}

/** Label ids belong to one account, so they are offered for one account only. */
function LabelChoices({
  targets,
  onChange,
}: {
  targets: readonly Target[];
  onChange: (change: Change) => void;
}) {
  const [info, setInfo] = useState<MailInfo | "failed" | null>(null);
  const accountId = targets[0]?.accountId ?? null;
  const mixed = targets.some((t) => t.accountId !== accountId);

  useEffect(() => {
    if (mixed || accountId === null) return;
    let cancelled = false;
    mailInfo(accountId)
      .then((loaded) => {
        if (!cancelled) setInfo(loaded);
      })
      .catch(() => {
        if (!cancelled) setInfo("failed");
      });
    return () => {
      cancelled = true;
    };
  }, [accountId, mixed]);

  if (mixed) return <p className="rl-menu__note">{strings.mail.labelsOneAccount}</p>;
  if (info === null) return <p className="rl-menu__note">{strings.common.loading}</p>;
  if (info === "failed" || info.failures.length > 0) {
    return <p className="rl-menu__note">{strings.mail.labelsFailed}</p>;
  }
  if (info.labels.length === 0) return <p className="rl-menu__note">{strings.mail.noLabels}</p>;

  return info.labels.map((label) => {
    const carrying = targets.filter((t) => t.labels.includes(label.id)).length;
    const all = carrying === targets.length;
    return (
      <label key={label.id} className="rl-menu__item">
        <input
          type="checkbox"
          checked={all}
          ref={(input) => {
            if (input) input.indeterminate = carrying > 0 && !all;
          }}
          onChange={() => onChange({ kind: "label", labelId: label.id, add: !all })}
        />
        <span>{label.name}</span>
      </label>
    );
  });
}

interface ChangeMenusProps {
  targets: readonly Target[];
  disabled: boolean;
  onChange: (change: Change) => void;
}

/** "Labels" and "Move to tab", for one conversation or a selection. */
export function ChangeMenus({ targets, disabled, onChange }: ChangeMenusProps) {
  const { hiddenCategories } = useInboxSettings();
  const removed = targets.some((t) => t.labels.includes("SPAM") || t.labels.includes("TRASH"));
  if (targets.length === 0 || removed) return null;
  const inInbox = targets.every((t) => t.labels.includes("INBOX"));

  return (
    <>
      <Menu label={strings.mail.labels} icon={<Tag size={16} />} disabled={disabled}>
        {() => <LabelChoices targets={targets} onChange={onChange} />}
      </Menu>
      {inInbox ? (
        <Menu label={strings.mail.moveToTab} icon={<FolderInput size={16} />} disabled={disabled}>
          {(close) =>
            visibleCategories(hiddenCategories).map((category) => (
              <button
                key={category}
                type="button"
                className="rl-menu__item"
                disabled={targets.every((t) => categoryOf(t.labels) === category)}
                onClick={() => {
                  close();
                  onChange({ kind: "category", category });
                }}
              >
                {strings.inbox.categories[category]}
              </button>
            ))
          }
        </Menu>
      ) : null}
    </>
  );
}
