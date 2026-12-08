import { ChevronsUpDown, Plus, Users } from "lucide-react";
import { useState } from "react";
import { strings } from "../i18n/strings";
import { Avatar } from "../ui/Avatar";
import { AccountDot } from "./AccountDot";
import { useAccounts } from "./AccountsProvider";
import type { Selection } from "./selection";

interface AccountSwitcherProps {
  selection: Selection;
  onSelect: (selection: Selection) => void;
}

export function AccountSwitcher({ selection, onSelect }: AccountSwitcherProps) {
  const { accounts, openConnect } = useAccounts();
  const [open, setOpen] = useState(false);
  const current = accounts.find((a) => a.id === selection) ?? null;
  const label =
    accounts.length === 0
      ? strings.nav.accountSwitcher
      : (current?.email ?? strings.nav.allInboxes);

  function choose(next: Selection) {
    onSelect(next);
    setOpen(false);
  }

  return (
    <div
      className="rl-switcher"
      onKeyDown={(e) => {
        if (e.key === "Escape") setOpen(false);
      }}
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false);
      }}
    >
      {open ? (
        <div className="rl-switcher__menu" role="menu" aria-label={strings.nav.switchAccount}>
          {accounts.length > 0 ? (
            <button
              type="button"
              role="menuitemradio"
              aria-checked={selection === "all"}
              className="rl-navitem"
              onClick={() => choose("all")}
            >
              <span className="rl-navitem__label">{strings.nav.allInboxes}</span>
            </button>
          ) : null}
          {accounts.map((a) => (
            <button
              key={a.id}
              type="button"
              role="menuitemradio"
              aria-checked={selection === a.id}
              className="rl-navitem"
              onClick={() => choose(a.id)}
            >
              <AccountDot accountId={a.id} />
              <span className="rl-navitem__label">{a.email}</span>
              {a.status === "auth_required" ? (
                <span className="rl-label-md rl-warning">{strings.accounts.reconnect}</span>
              ) : null}
            </button>
          ))}
          <button
            type="button"
            role="menuitem"
            className="rl-navitem"
            onClick={() => {
              setOpen(false);
              openConnect(null);
            }}
          >
            <Plus size={16} aria-hidden="true" />
            <span className="rl-navitem__label">{strings.accounts.add}</span>
          </button>
        </div>
      ) : null}
      <button
        type="button"
        className="rl-account"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={`${strings.nav.switchAccount}: ${label}`}
        onClick={() => setOpen((v) => !v)}
      >
        {current === null && accounts.length > 0 ? (
          <span className="rl-avatar" aria-hidden="true">
            <Users size={14} />
          </span>
        ) : (
          <Avatar name={current ? (current.displayName ?? current.email) : "?"} />
        )}
        <span className="rl-account__text">
          <span className="rl-account__line rl-label-md">
            {current ? <AccountDot accountId={current.id} /> : null} {label}
          </span>
          {current === null && accounts.length > 0 ? (
            <span className="rl-account__line rl-body-sm rl-muted">
              {strings.nav.accountCount(accounts.length)}
            </span>
          ) : null}
        </span>
        <ChevronsUpDown size={14} aria-hidden="true" />
      </button>
    </div>
  );
}
