import { lazy, Suspense, useState } from "react";
import { useAccounts } from "./accounts/AccountsProvider";
import { ConnectDialog } from "./accounts/ConnectDialog";
import type { Selection } from "./accounts/selection";
import { strings } from "./i18n/strings";
import { MailView } from "./shell/MailView";
import { DEFAULT_VIEW } from "./shell/navigation";
import type { View } from "./shell/navigation";
import { SettingsView } from "./shell/SettingsView";
import { Sidebar } from "./shell/Sidebar";
import { TitleBar } from "./shell/TitleBar";
import { LoadingState } from "./ui/StateView";
import "./shell/shell.css";

// Compiled out of release bundles: `import.meta.env.DEV` is a build-time constant.
const Diagnostics = import.meta.env.DEV ? lazy(() => import("./diagnostics/Diagnostics")) : null;

export default function App() {
  const [view, setView] = useState<View>(DEFAULT_VIEW);
  const [collapsed, setCollapsed] = useState(false);
  const [chosen, setChosen] = useState<Selection>("all");
  const { accounts } = useAccounts();
  // A removed account falls back to the combined view.
  const current = accounts.find((a) => a.id === chosen) ?? null;
  const selection: Selection = current ? current.id : "all";
  const needsReconnect = accounts.some((a) => a.status === "auth_required");
  const accountLabel =
    accounts.length === 0 ? strings.titleBar.noAccount : (current?.email ?? strings.nav.allInboxes);

  return (
    <div className="rl-app">
      <TitleBar
        accountLabel={accountLabel}
        syncLabel={needsReconnect ? strings.sync.reconnect : strings.sync.idle}
        syncTone={needsReconnect ? "warning" : "neutral"}
      />
      <div className={`rl-workspace ${collapsed ? "rl-workspace--collapsed" : ""}`}>
        <Sidebar
          view={view}
          onNavigate={setView}
          collapsed={collapsed}
          onToggleCollapsed={() => setCollapsed((c) => !c)}
          showDiagnostics={Diagnostics !== null}
          selection={selection}
          onSelect={setChosen}
        />
        <main className="rl-main">
          {view.kind === "mailbox" ? <MailView mailbox={view.id} selection={selection} /> : null}
          {view.kind === "settings" ? <SettingsView /> : null}
          {view.kind === "diagnostics" && Diagnostics ? (
            <Suspense fallback={<LoadingState title={strings.common.loading} />}>
              <Diagnostics />
            </Suspense>
          ) : null}
        </main>
      </div>
      <ConnectDialog />
    </div>
  );
}
