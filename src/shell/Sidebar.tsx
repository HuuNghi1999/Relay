import { ChevronsUpDown, PanelLeft, Pencil, Settings, Wrench } from "lucide-react";
import { strings } from "../i18n/strings";
import { Avatar } from "../ui/Avatar";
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
  /** Real unread counts arrive with Gmail sync (M3); until then none are shown. */
  unreadCounts?: Partial<Record<string, number>>;
  showDiagnostics: boolean;
}

export function Sidebar({
  view,
  onNavigate,
  collapsed,
  onToggleCollapsed,
  unreadCounts = {},
  showDiagnostics,
}: SidebarProps) {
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
            disabled
            title={strings.nav.composeDisabled}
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
                  <Badge count={unreadCounts[id]} />
                </button>
              </li>
            );
          })}
        </ul>
      </nav>

      <section className="rl-sidebar__section" aria-label={strings.nav.labels}>
        <h2 className="rl-label-md rl-sidebar__heading">{strings.nav.labels}</h2>
        <p className="rl-body-sm rl-sidebar__muted">{strings.nav.noLabels}</p>
      </section>

      <div className="rl-sidebar__spacer" />

      <div className="rl-account" aria-label={strings.nav.accountSwitcher}>
        <Avatar name="?" />
        <span className="rl-account__text rl-body-sm">{strings.nav.accountSwitcher}</span>
        <ChevronsUpDown size={14} aria-hidden="true" />
      </div>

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
