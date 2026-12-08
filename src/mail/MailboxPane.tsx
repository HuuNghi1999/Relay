import { RefreshCw } from "lucide-react";
import { useState } from "react";
import { useAccounts } from "../accounts/AccountsProvider";
import type { Selection } from "../accounts/selection";
import { strings } from "../i18n/strings";
import type { MailboxRef, MailThreadSummary } from "../ipc/mail";
import type { InboxCategory, InboxLayout } from "../ipc/settings";
import { visibleCategories } from "../settings/categories";
import { useInboxSettings } from "../settings/InboxSettingsProvider";
import { Banner } from "../ui/Banner";
import { IconButton } from "../ui/IconButton";
import { CategoryTabs, panelId, tabId } from "./CategoryTabs";
import { ThreadReader } from "./ThreadReader";
import { ThreadsPanel } from "./ThreadsPanel";
import { useCategoryCounts } from "./useCategoryCounts";

interface MailboxPaneProps {
  selection: Selection;
  mailbox: MailboxRef;
  title: string;
}

const LAYOUTS: ReadonlyArray<{ value: InboxLayout; label: string }> = [
  { value: "categories", label: strings.inbox.byCategory },
  { value: "single", label: strings.inbox.allInOne },
];

/** List and reader for one mailbox of one account (or All Inboxes). */
export function MailboxPane({ selection, mailbox, title }: MailboxPaneProps) {
  const { accounts } = useAccounts();
  const { inboxLayout, hiddenCategories, setLayout } = useInboxSettings();
  const accountId = selection === "all" ? null : selection;
  const isInbox = mailbox.kind === "inbox";
  const tabbed = isInbox && inboxLayout === "categories";
  const categories = visibleCategories(hiddenCategories);

  const [open, setOpen] = useState<MailThreadSummary | null>(null);
  const [chosen, setChosen] = useState<InboxCategory>("primary");
  const [visited, setVisited] = useState<InboxCategory[]>([]);
  const [generation, setGeneration] = useState(0);
  const [saveFailed, setSaveFailed] = useState(false);
  const category = categories.includes(chosen) ? chosen : "primary";
  const counts = useCategoryCounts(accountId, hiddenCategories, tabbed, generation);

  const emailOf = (id: number) => accounts.find((a) => a.id === id)?.email ?? "";

  function select(next: InboxCategory) {
    setVisited((seen) => [...new Set([...seen, category])]);
    setChosen(next);
  }

  function refresh() {
    setVisited([]); // other tabs reload when next opened
    setGeneration((g) => g + 1);
  }

  async function choose(layout: InboxLayout) {
    try {
      await setLayout(layout);
      setSaveFailed(false);
    } catch {
      setSaveFailed(true);
    }
  }

  const loaded = categories.filter((c) => c === category || visited.includes(c));

  return (
    <>
      {open ? (
        <div className="rl-main__scroll">
          <ThreadReader
            accountId={open.accountId}
            accountEmail={emailOf(open.accountId)}
            threadId={open.id}
            onBack={() => setOpen(null)}
          />
        </div>
      ) : (
        <>
          <div className="rl-main__header rl-main__header--spread">
            <h1 className="rl-headline-md" style={{ margin: 0 }}>
              {title}
            </h1>
            <div className="rl-main__tools">
              {isInbox ? (
                <div className="rl-segmented" role="group" aria-label={strings.inbox.layout}>
                  {LAYOUTS.map((option) => (
                    <button
                      key={option.value}
                      type="button"
                      className="rl-segmented__option rl-body-sm"
                      aria-pressed={inboxLayout === option.value}
                      onClick={() => void choose(option.value)}
                    >
                      {option.label}
                    </button>
                  ))}
                </div>
              ) : null}
              <IconButton
                label={strings.mail.refresh}
                icon={<RefreshCw size={16} />}
                onClick={refresh}
              />
            </div>
          </div>
          {saveFailed ? <Banner tone="error">{strings.inbox.saveFailed}</Banner> : null}
          {tabbed ? (
            <CategoryTabs
              categories={categories}
              active={category}
              counts={counts}
              onSelect={select}
            />
          ) : null}
        </>
      )}

      {tabbed ? (
        loaded.map((c) => (
          <ThreadsPanel
            key={`${generation}:${c}:${hiddenCategories.join()}`}
            accountId={accountId}
            mailbox={{ kind: "category", category: c, hidden: hiddenCategories }}
            active={!open && c === category}
            onOpen={setOpen}
            id={panelId(c)}
            labelledBy={tabId(c)}
          />
        ))
      ) : (
        <ThreadsPanel
          key={`${generation}:all`}
          accountId={accountId}
          mailbox={mailbox}
          active={!open}
          onOpen={setOpen}
        />
      )}
    </>
  );
}
