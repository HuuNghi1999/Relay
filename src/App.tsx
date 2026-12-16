import { lazy, Suspense, useEffect, useState } from "react";
import { useAccounts } from "./accounts/AccountsProvider";
import { ConnectDialog } from "./accounts/ConnectDialog";
import type { Selection } from "./accounts/selection";
import { ComposeProvider } from "./compose/ComposeProvider";
import { strings } from "./i18n/strings";
import type { MailboxRef } from "./ipc/mail";
import { onMailOpen } from "./ipc/sync";
import { useSyncActivity, useSyncStatus } from "./mail/SyncProvider";
import { useMailInfo } from "./mail/useMailInfo";
import { MailView } from "./shell/MailView";
import { DEFAULT_VIEW, mailboxLabel, sameView } from "./shell/navigation";
import type { View } from "./shell/navigation";
import { SettingsView } from "./shell/SettingsView";
import { Sidebar } from "./shell/Sidebar";
import { TitleBar } from "./shell/TitleBar";
import { LoadingState } from "./ui/StateView";
import type { PillTone } from "./ui/StatusPill";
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
  // A notification was clicked: the conversation to show, once.
  const [openRequest, setOpenRequest] = useState<{
    accountId: number;
    threadId: string;
    nonce: number;
  } | null>(null);
  // Bumped after a mail action so the sidebar count is read again.
  const [mailTick, setMailTick] = useState(0);
  const mailChanged = () => setMailTick((n) => n + 1);
  // Counts in the sidebar also follow what background sync notices.
  const syncActivity = useSyncActivity();
  const syncStatus = useSyncStatus();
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
    mailTick + syncActivity,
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
    setOpenRequest(null);
    setView(next);
  }

  // Clicking a notification goes to that account's Inbox, and opens the
  // conversation when the notification was about one.
  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    onMailOpen((target) => {
      setChosen(target.accountId);
      setSearch(null);
      setView(DEFAULT_VIEW);
      setOpenRequest(
        target.threadId === null
          ? null
          : { accountId: target.accountId, threadId: target.threadId, nonce: Date.now() },
      );
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => undefined); // no notifications without the Tauri runtime
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  // What the title bar says about background sync, in order of importance.
  const anyActive = accounts.some((a) => a.status === "active");
  const sync: { label: string; tone: PillTone } = needsReconnect
    ? { label: strings.sync.reconnect, tone: "warning" }
    : !anyActive
      ? { label: strings.sync.idle, tone: "neutral" }
      : syncStatus === null
        ? { label: strings.sync.checking, tone: "neutral" }
        : syncStatus.failing > 0
          ? { label: strings.sync.problem, tone: "warning" }
          : {
              label: strings.sync.at(
                new Date(syncStatus.checkedAtMs).toLocaleTimeString([], {
                  hour: "2-digit",
                  minute: "2-digit",
                }),
              ),
              tone: "synced",
            };

  return (
    <ComposeProvider defaultAccountId={current?.id ?? null}>
      <div className="rl-app">
        <TitleBar accountLabel={accountLabel} syncLabel={sync.label} syncTone={sync.tone} />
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
                openRequest={openRequest}
                onOpenHandled={() => setOpenRequest(null)}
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
