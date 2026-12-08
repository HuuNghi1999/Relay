import { PanelLeft, Pencil, Settings, Wrench } from "lucide-react";
import { AccountSwitcher } from "../accounts/AccountSwitcher";
import type { Selection } from "../accounts/selection";
import { useCompose } from "../compose/ComposeProvider";
import type { MailInfo } from "../ipc/mail";
import { strings } from "../i18n/strings";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { IconButton } from "../ui/IconButton";
import { MAILBOXES, sameView } from "./navigation";
import type { View } from "./navigation";

interface SidebarProps {
  view: View;
  onNavigate: (view: View) => void;
  collapsed: boolean;
  onToggleCollapsed: () => void;
  /** Unread count, and labels when a single account is selected. */
  info: MailInfo;
  showDiagnostics: boolean;
  selection: Selection;
  onSelect: (selection: Selection) => void;
}

export function Sidebar({
  view,
  onNavigate,
  collapsed,
  onToggleCollapsed,
  info,
  showDiagnostics,
  selection,
  onSelect,
}: SidebarProps) {
  const { canCompose, blockedReason, compose } = useCompose();
  const settingsView: View = { kind: "settings" };
  const diagnosticsView: View = { kind: "diagnostics" };

  return (
    <aside className={`rl-sidebar ${collapsed ? "rl-sidebar--collapsed" : ""}`}>
      <div className="rl-sidebar__top">
        {collapsed ? null : (
          <Button
            variant="primary"
            icon={<Pencil size={16} />}
            shortcut="C"
            disabled={!canCompose}
            title={blockedReason}
            onClick={compose}
          >
            {strings.nav.compose}
          </Button>
        )}
        <IconButton
          label={collapsed ? strings.nav.expand : strings.nav.collapse}
          icon={<PanelLeft size={16} />}
          onClick={onToggleCollapsed}
        />
      </div>

      <nav aria-label={strings.nav.mailboxes}>
        <ul className="rl-sidebar__nav">
          {MAILBOXES.map(({ id, label, icon: Icon }) => {
            const target: View = { kind: "mailbox", id };
            const current = sameView(view, target);
            return (
              <li key={id}>
                <button
                  type="button"
                  className="rl-navitem"
                  aria-current={current ? "page" : undefined}
                  aria-label={collapsed ? label : undefined}
                  title={collapsed ? label : undefined}
                  onClick={() => onNavigate(target)}
                >
                  <Icon size={18} aria-hidden="true" />
                  <span className="rl-navitem__label rl-label-lg">{label}</span>
                  <Badge count={id === "inbox" ? info.inboxUnread : 0} />
                </button>
              </li>
            );
          })}
        </ul>
      </nav>

      <section className="rl-sidebar__section" aria-label={strings.nav.labels}>
        <h2 className="rl-label-md rl-sidebar__heading">{strings.nav.labels}</h2>
        {info.labels.length === 0 ? (
          <p className="rl-body-sm rl-sidebar__muted">
            {selection === "all" ? strings.nav.labelsPerAccount : strings.nav.noLabels}
          </p>
        ) : (
          <ul className="rl-sidebar__nav">
            {info.labels.map((label) => {
              const target: View = {
                kind: "label",
                accountId: label.accountId,
                id: label.id,
                name: label.name,
              };
              return (
                <li key={label.id}>
                  <button
                    type="button"
                    className="rl-navitem"
                    aria-current={sameView(view, target) ? "page" : undefined}
                    onClick={() => onNavigate(target)}
                  >
                    <span className="rl-navitem__label rl-body-md">{label.name}</span>
                  </button>
                </li>
              );
            })}
          </ul>
        )}
      </section>

      <div className="rl-sidebar__spacer" />

      <AccountSwitcher selection={selection} onSelect={onSelect} />

      <ul className="rl-sidebar__nav">
        {showDiagnostics ? (
          <li>
            <button
              type="button"
              className="rl-navitem"
              aria-current={sameView(view, diagnosticsView) ? "page" : undefined}
              aria-label={collapsed ? strings.nav.diagnostics : undefined}
              title={collapsed ? strings.nav.diagnostics : undefined}
              onClick={() => onNavigate(diagnosticsView)}
            >
              <Wrench size={18} aria-hidden="true" />
              <span className="rl-navitem__label rl-label-lg">{strings.nav.diagnostics}</span>
            </button>
          </li>
        ) : null}
        <li>
          <button
            type="button"
            className="rl-navitem"
            aria-current={sameView(view, settingsView) ? "page" : undefined}
            aria-label={collapsed ? strings.nav.settings : undefined}
            title={collapsed ? strings.nav.settings : undefined}
            onClick={() => onNavigate(settingsView)}
          >
            <Settings size={18} aria-hidden="true" />
            <span className="rl-navitem__label rl-label-lg">{strings.nav.settings}</span>
          </button>
        </li>
      </ul>
    </aside>
  );
}
