import { lazy, Suspense, useState } from "react";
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

  return (
    <div className="rl-app">
      <TitleBar accountLabel={strings.titleBar.noAccount} syncLabel={strings.sync.idle} />
      <div className={`rl-workspace ${collapsed ? "rl-workspace--collapsed" : ""}`}>
        <Sidebar
          view={view}
          onNavigate={setView}
          collapsed={collapsed}
          onToggleCollapsed={() => setCollapsed((c) => !c)}
          showDiagnostics={Diagnostics !== null}
        />
        <main className="rl-main">
          {view.kind === "mailbox" ? <MailView mailbox={view.id} /> : null}
          {view.kind === "settings" ? <SettingsView /> : null}
          {view.kind === "diagnostics" && Diagnostics ? (
            <Suspense fallback={<LoadingState title={strings.common.loading} />}>
              <Diagnostics />
            </Suspense>
          ) : null}
        </main>
      </div>
    </div>
  );
}
