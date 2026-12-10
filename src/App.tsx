import { lazy, Suspense, useState } from "react";
import { useAccounts } from "./accounts/AccountsProvider";
import { ConnectDialog } from "./accounts/ConnectDialog";
import type { Selection } from "./accounts/selection";
import { ComposeProvider } from "./compose/ComposeProvider";
import { strings } from "./i18n/strings";
import type { MailboxRef } from "./ipc/mail";
import { useMailInfo } from "./mail/useMailInfo";
import { MailView } from "./shell/MailView";
import { DEFAULT_VIEW, mailboxLabel, sameView } from "./shell/navigation";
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
  // A Gmail search showing its results, as typed. Leaving the mailbox ends it.
  const [search, setSearch] = useState<string | null>(null);
  const { accounts } = useAccounts();
  // Bumped after a mail action so the sidebar count is read again.
  const [mailTick, setMailTick] = useState(0);
  const mailChanged = () => setMailTick((n) => n + 1);
  // Choosing the mailbox already shown goes back to its list.
  const [listResets, setListResets] = useState(0);
  // A removed account falls back to the combined view.
  const current = accounts.find((a) => a.id === chosen) ?? null;
  const selection: Selection = current ? current.id : "all";
  const needsReconnect = accounts.some((a) => a.status === "auth_required");
  const accountLabel =
    accounts.length === 0 ? strings.titleBar.noAccount : (current?.email ?? strings.nav.allInboxes);

  const info = useMailInfo(
    current?.id ?? null,
    accounts.some((a) => a.status === "active"),
    accounts.map((a) => `${a.id}${a.status}${a.includeInAllInboxes}`).join(),
    mailTick,
  );
  // A label belongs to one account; after switching away, show the inbox.
  const shown: View = view.kind === "label" && view.accountId !== selection ? DEFAULT_VIEW : view;

  // One element for every mailbox and for search, so the search box keeps its
  // text and focus while results come and go.
  let reading: { mailbox: MailboxRef; title: string } | null = null;
  if (shown.kind === "mailbox" || shown.kind === "label") {
    if (search !== null) {
      reading = { mailbox: { kind: "search", query: search }, title: strings.search.results };
    } else if (shown.kind === "mailbox") {
      reading = { mailbox: { kind: shown.id }, title: mailboxLabel(shown.id) };
    } else {
      reading = { mailbox: { kind: "label", id: shown.id }, title: shown.name };
    }
  }

  function navigate(next: View) {
    if (sameView(next, shown)) setListResets((n) => n + 1);
    setSearch(null);
    setView(next);
  }

  return (
    <ComposeProvider defaultAccountId={current?.id ?? null}>
      <div className="rl-app">
        <TitleBar
          accountLabel={accountLabel}
          syncLabel={needsReconnect ? strings.sync.reconnect : strings.sync.idle}
          syncTone={needsReconnect ? "warning" : "neutral"}
        />
        <div className={`rl-workspace ${collapsed ? "rl-workspace--collapsed" : ""}`}>
          <Sidebar
            view={shown}
            info={info}
            onNavigate={navigate}
            collapsed={collapsed}
            onToggleCollapsed={() => setCollapsed((c) => !c)}
            showDiagnostics={Diagnostics !== null}
            selection={selection}
            onSelect={setChosen}
          />
          <main className="rl-main">
            {reading ? (
              <MailView
                mailbox={reading.mailbox}
                reset={listResets}
                title={reading.title}
                search={search}
                onSearch={setSearch}
                onClearSearch={() => setSearch(null)}
                onMailChanged={mailChanged}
                selection={selection}
              />
            ) : null}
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
    </ComposeProvider>
  );
}
