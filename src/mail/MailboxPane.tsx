import { RefreshCw } from "lucide-react";
import { useState } from "react";
import { useAccounts } from "../accounts/AccountsProvider";
import type { Selection } from "../accounts/selection";
import { strings } from "../i18n/strings";
import { IpcError } from "../ipc/client";
import { mailThreadAct } from "../ipc/mail";
import type { MailboxRef, MailThread, MailThreadSummary, ThreadAction } from "../ipc/mail";
import type { InboxCategory, InboxLayout } from "../ipc/settings";
import { visibleCategories } from "../settings/categories";
import { useInboxSettings } from "../settings/InboxSettingsProvider";
import { Banner } from "../ui/Banner";
import { Button } from "../ui/Button";
import { IconButton } from "../ui/IconButton";
import { closesReader, editFor, rowKey, undoFor } from "./actions";
import type { RowEdit, RowEdits, Undo } from "./actions";
import { CategoryTabs, panelId, tabId } from "./CategoryTabs";
import { ThreadReader } from "./ThreadReader";
import { ThreadsPanel } from "./ThreadsPanel";
import { useCategoryCounts } from "./useCategoryCounts";

interface MailboxPaneProps {
  selection: Selection;
  mailbox: MailboxRef;
  title: string;
  /** Something changed in Gmail, so counts shown elsewhere are stale. */
  onMailChanged: () => void;
}

interface Undoable extends Undo {
  accountId: number;
  threadId: string;
  /** The row as it was edited before the action. */
  previous: RowEdit;
}

const LAYOUTS: ReadonlyArray<{ value: InboxLayout; label: string }> = [
  { value: "categories", label: strings.inbox.byCategory },
  { value: "single", label: strings.inbox.allInOne },
];

/** List and reader for one mailbox of one account (or All Inboxes). */
export function MailboxPane({ selection, mailbox, title, onMailChanged }: MailboxPaneProps) {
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
  const [edits, setEdits] = useState<RowEdits>({});
  const [undo, setUndo] = useState<Undoable | null>(null);
  const [undoError, setUndoError] = useState<string | null>(null);
  const [changes, setChanges] = useState(0);
  const counts = useCategoryCounts(accountId, hiddenCategories, tabbed, `${generation}:${changes}`);

  function changed() {
    setChanges((n) => n + 1);
    onMailChanged();
  }

  function acted(thread: MailThreadSummary, action: ThreadAction, before: MailThread) {
    const key = rowKey(thread);
    const previous = edits[key] ?? {};
    setEdits((all) => ({ ...all, [key]: { ...all[key], ...editFor(action, mailbox) } }));
    if (closesReader(action)) {
      // Only if the user has not already moved on to another conversation.
      setOpen((current) => (current && rowKey(current) === key ? null : current));
      setUndoError(null);
      const offer = undoFor(action, before);
      setUndo(
        offer ? { ...offer, accountId: thread.accountId, threadId: thread.id, previous } : null,
      );
    }
    changed();
  }

  async function revert(last: Undoable) {
    setUndo(null);
    try {
      for (const action of last.actions) {
        await mailThreadAct(last.accountId, last.threadId, action);
      }
      const key = rowKey({ accountId: last.accountId, id: last.threadId });
      setEdits((all) => ({ ...all, [key]: last.previous }));
    } catch (e) {
      setUndoError(e instanceof IpcError ? e.message : strings.mail.undoFailed);
    }
    changed();
  }

  const emailOf = (id: number) => accounts.find((a) => a.id === id)?.email ?? "";

  function select(next: InboxCategory) {
    setVisited((seen) => [...new Set([...seen, category])]);
    setChosen(next);
  }

  function refresh() {
    setVisited([]); // other tabs reload when next opened
    setEdits({}); // what Gmail returns now is the truth
    setUndo(null);
    setUndoError(null);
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
            onActed={(action, before) => acted(open, action, before)}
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
          {undo ? (
            <Banner action={<Button onClick={() => void revert(undo)}>{strings.mail.undo}</Button>}>
              {undo.message}
            </Banner>
          ) : null}
          {undoError ? <Banner tone="error">{undoError}</Banner> : null}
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
            edits={edits}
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
          edits={edits}
          onOpen={setOpen}
        />
      )}
    </>
  );
}
