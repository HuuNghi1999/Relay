import { RefreshCw } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useAccounts } from "../accounts/AccountsProvider";
import type { Selection } from "../accounts/selection";
import { strings } from "../i18n/strings";
import { IpcError } from "../ipc/client";
import type { MailboxRef, MailThreadSummary } from "../ipc/mail";
import type { InboxCategory, InboxLayout } from "../ipc/settings";
import { visibleCategories } from "../settings/categories";
import { useInboxSettings } from "../settings/InboxSettingsProvider";
import { Banner } from "../ui/Banner";
import { Button } from "../ui/Button";
import { IconButton } from "../ui/IconButton";
import {
  alreadyDone,
  closesReader,
  doing,
  doneMessage,
  editFor,
  perform,
  rowKey,
  targetOf,
  undoFor,
} from "./actions";
import type { Change, RowEdit, RowEdits, Target } from "./actions";
import { CategoryTabs, panelId, tabId } from "./CategoryTabs";
import { SelectionBar } from "./SelectionBar";
import { ThreadReader } from "./ThreadReader";
import { ThreadsPanel } from "./ThreadsPanel";
import { useSyncActivity } from "./SyncProvider";
import { useCategoryCounts } from "./useCategoryCounts";
import { useListKeys } from "./useListKeys";

interface MailboxPaneProps {
  selection: Selection;
  mailbox: MailboxRef;
  title: string;
  /** A conversation to open straight away (a notification was clicked). */
  openRequest: { accountId: number; threadId: string; nonce: number } | null;
  onOpenHandled: () => void;
  /** Something changed in Gmail, so counts shown elsewhere are stale. */
  onMailChanged: () => void;
}

/** How to put one conversation back. */
interface UndoStep {
  target: Target;
  /** Run in order. */
  changes: Change[];
  /** The row as it was edited before. */
  previous: RowEdit;
}

interface Undoable {
  message: string;
  steps: UndoStep[];
}

const LAYOUTS: ReadonlyArray<{ value: InboxLayout; label: string }> = [
  { value: "categories", label: strings.inbox.byCategory },
  { value: "single", label: strings.inbox.allInOne },
];

/** List and reader for one mailbox of one account (or All Inboxes). */
export function MailboxPane({
  selection,
  mailbox,
  title,
  openRequest,
  onOpenHandled,
  onMailChanged,
}: MailboxPaneProps) {
  const { accounts } = useAccounts();
  const { inboxLayout, hiddenCategories, setLayout } = useInboxSettings();
  const accountId = selection === "all" ? null : selection;
  const isInbox = mailbox.kind === "inbox";
  const tabbed = isInbox && inboxLayout === "categories";
  const categories = visibleCategories(hiddenCategories);

  const [open, setOpen] = useState<MailThreadSummary | null>(null);
  // Opens the requested conversation once, while rendering: the reader only
  // needs the ids, and it reads the rest from Gmail.
  const [handled, setHandled] = useState<number | null>(null);
  if (openRequest && openRequest.nonce !== handled) {
    setHandled(openRequest.nonce);
    setOpen({
      accountId: openRequest.accountId,
      id: openRequest.threadId,
      senders: [],
      subject: "",
      snippet: "",
      dateMs: 0,
      unread: false,
      starred: false,
      messageCount: 1,
      labels: [],
    });
  }
  useEffect(() => {
    if (openRequest) onOpenHandled();
  }, [openRequest, onOpenHandled]);
  const [chosen, setChosen] = useState<InboxCategory>("primary");
  const [visited, setVisited] = useState<InboxCategory[]>([]);
  const [generation, setGeneration] = useState(0);
  const [saveFailed, setSaveFailed] = useState(false);
  const category = categories.includes(chosen) ? chosen : "primary";
  const [edits, setEdits] = useState<RowEdits>({});
  const [undo, setUndo] = useState<Undoable | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [picked, setSelection] = useState<ReadonlyMap<string, MailThreadSummary>>(new Map());
  const [busy, setBusy] = useState(false);
  const working = useRef(false);
  const [changes, setChanges] = useState(0);
  // Also counted again when sync sees a change, such as mail read elsewhere.
  const synced = useSyncActivity();
  const counts = useCategoryCounts(
    accountId,
    hiddenCategories,
    tabbed,
    `${generation}:${changes}:${synced}`,
  );

  function changed() {
    setChanges((n) => n + 1);
    onMailChanged();
  }

  const targets = [...picked].map(([key, row]) => targetOf(row, edits[key]));
  const selected = new Set(picked.keys());

  const clearSelection = () => setSelection(new Map());

  function select(rows: MailThreadSummary[], on: boolean) {
    setSelection((current) => {
      const next = new Map(current);
      for (const row of rows) {
        if (on) next.set(rowKey(row), row);
        else next.delete(rowKey(row));
      }
      return next;
    });
  }

  /** Reflects a change Gmail accepted and says how to take it back. */
  function record(before: Target, change: Change): UndoStep | null {
    const key = rowKey(before);
    const previous = edits[key] ?? {};
    const edit = editFor(change, mailbox, before);
    setEdits((all) => ({ ...all, [key]: { ...all[key], ...edit } }));
    if (closesReader(change)) {
      // Only if the user has not already moved on to another conversation.
      setOpen((current) => (current && rowKey(current) === key ? null : current));
    }
    // Other tabs may now be out of date; they reload when next opened.
    if (change.kind === "category") setVisited([]);
    if (edit.gone || edit.movedTo) {
      setSelection((current) => {
        const next = new Map(current);
        next.delete(key);
        return next;
      });
    }
    const back = undoFor(change, before);
    return back ? { target: before, changes: back, previous } : null;
  }

  function offer(change: Change, steps: UndoStep[]) {
    if (steps.length === 0) return;
    setUndo({ message: doneMessage(change, steps.length), steps });
  }

  function actedInReader(change: Change, before: Target) {
    const step = record(before, change);
    setError(null);
    if (step) offer(change, [step]);
    else if (closesReader(change)) setUndo(null);
    changed();
  }

  /** One conversation at a time, so a refusal stops nothing else. */
  async function change(list: Target[], what: Change) {
    const todo = list.filter((t) => !alreadyDone(t, what));
    if (working.current || todo.length === 0) return;
    working.current = true;
    setBusy(true);
    setError(null);
    const steps: UndoStep[] = [];
    const failures: unknown[] = [];
    for (const target of todo) {
      try {
        await perform(target, what);
        const step = record(target, what);
        if (step) steps.push(step);
      } catch (e) {
        failures.push(e);
      }
    }
    const first = failures[0];
    if (first !== undefined) {
      const reason = first instanceof IpcError ? first.message : strings.mail.actionFailed;
      setError(
        todo.length === 1 ? reason : strings.mail.someFailed(failures.length, todo.length, reason),
      );
    }
    offer(what, steps);
    working.current = false;
    setBusy(false);
    if (failures.length < todo.length) changed();
  }

  function star(row: MailThreadSummary) {
    const target = targetOf(row, edits[rowKey(row)]);
    void change([target], doing(target.starred ? "unstar" : "star"));
  }

  async function revert(last: Undoable) {
    setUndo(null);
    setError(null);
    for (const step of last.steps) {
      try {
        for (const back of step.changes) {
          await perform(step.target, back);
        }
        setEdits((all) => ({ ...all, [rowKey(step.target)]: step.previous }));
        if (step.changes.some((c) => c.kind === "category")) setVisited([]);
      } catch (e) {
        setError(e instanceof IpcError ? e.message : strings.mail.undoFailed);
      }
    }
    changed();
  }

  function openThread(thread: MailThreadSummary) {
    clearSelection();
    setError(null);
    setOpen(thread);
  }

  useListKeys(!open, clearSelection);
  const controls = { selected, busy, onSelect: select, onStar: star };

  const emailOf = (id: number) => accounts.find((a) => a.id === id)?.email ?? "";

  function showTab(next: InboxCategory) {
    clearSelection();
    setVisited((seen) => [...new Set([...seen, category])]);
    setChosen(next);
  }

  function refresh() {
    setVisited([]); // other tabs reload when next opened
    setEdits({}); // what Gmail returns now is the truth
    setUndo(null);
    setError(null);
    clearSelection();
    setGeneration((g) => g + 1);
  }

  async function choose(layout: InboxLayout) {
    clearSelection();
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
            onActed={actedInReader}
          />
        </div>
      ) : (
        <>
          <div className="rl-main__header rl-main__header--spread">
            <div>
              <h1 className="rl-headline-md" style={{ margin: 0 }}>
                {title}
              </h1>
              {mailbox.kind === "search" ? (
                <>
                  <p className="rl-body-sm rl-muted" style={{ margin: 0 }}>
                    {strings.search.scope(
                      accountId === null ? strings.search.allAccounts : emailOf(accountId),
                      mailbox.query,
                    )}
                  </p>
                  <p className="rl-body-sm rl-muted" style={{ margin: 0 }}>
                    {strings.search.hint}
                  </p>
                </>
              ) : null}
            </div>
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
          {error ? <Banner tone="error">{error}</Banner> : null}
          {tabbed ? (
            <CategoryTabs
              categories={categories}
              active={category}
              counts={counts}
              onSelect={showTab}
            />
          ) : null}
          {targets.length > 0 ? (
            <SelectionBar
              targets={targets}
              busy={busy}
              onChange={(what) => void change(targets, what)}
              onClear={clearSelection}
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
            onOpen={openThread}
            controls={controls}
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
          onOpen={openThread}
          controls={controls}
        />
      )}
    </>
  );
}
