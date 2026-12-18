import { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { useAccounts } from "../accounts/AccountsProvider";
import { strings } from "../i18n/strings";
import { IpcError } from "../ipc/client";
import {
  mailComposePrefill,
  mailDraftDiscard,
  mailDraftRelease,
  mailDraftOpen,
  mailDraftRecover,
  mailSend,
} from "../ipc/mail";
import type { ComposeMode } from "../ipc/mail";
import { useInboxSettings } from "../settings/InboxSettingsProvider";
import { ComposeWindow } from "./ComposeWindow";
import { emptyDraft, outgoing } from "./draft";
import type { Draft, Outbox } from "./draft";
import { OutboxBar } from "./OutboxBar";
import { useDraftSaving } from "./useDraftSaving";

interface ComposeValue {
  /** False while no account can send, or another message still needs attention. */
  canCompose: boolean;
  /** Why not, for the disabled button. */
  blockedReason: string | undefined;
  compose: () => void;
  /** Rejects if the original message cannot be read. */
  answer: (
    mode: ComposeMode,
    original: { accountId: number; threadId: string; messageId: string },
  ) => Promise<void>;
  /** Continues a Gmail draft. Rejects if it cannot be edited here. */
  editDraft: (accountId: number, messageId: string) => Promise<void>;
}

const Context = createContext<ComposeValue | null>(null);

/** Controls in which "C" is just a letter. */
const TYPING =
  "textarea, select, input:not([type=checkbox]), [contenteditable=true], [role$=dialog]";

const SENT_NOTICE_MS = 8000;

export function ComposeProvider({
  defaultAccountId,
  children,
}: {
  /** The account a new message starts from. */
  defaultAccountId: number | null;
  children: ReactNode;
}) {
  const { accounts } = useAccounts();
  const { undoSendSeconds } = useInboxSettings();
  const [editing, setEditing] = useState<Draft | null>(null);
  const [outbox, setOutbox] = useState<Outbox | null>(null);
  const { status: saveStatus, save } = useDraftSaving(editing);
  const [closing, setClosing] = useState(false);
  const [discardError, setDiscardError] = useState<string | null>(null);

  // A message Gmail never received comes back where it was left.
  useEffect(() => {
    mailDraftRecover()
      .then((found) => {
        if (!found) return;
        const { accountId, message } = found;
        const draft: Draft = {
          ...emptyDraft(accountId),
          ...message,
          edited: true,
          recovered: true,
        };
        setEditing((current) => current ?? draft);
      })
      // The copy stays on disk for the next start.
      .catch(() => undefined);
  }, []);

  const senders = accounts.filter((a) => a.status === "active");
  const from =
    senders.find((a) => a.id === defaultAccountId) ??
    senders.find((a) => a.isDefaultSender) ??
    senders[0];
  // One message at a time, so Undo and retry never overwrite another one.
  const held = outbox !== null && outbox.status !== "sent";
  const canCompose = from !== undefined && editing === null && !held;
  const fromId = from?.id;
  const blockedReason =
    from === undefined
      ? strings.nav.composeDisabled
      : canCompose
        ? undefined
        : strings.compose.finishFirst;

  const compose = useCallback(() => {
    if (canCompose && fromId !== undefined) setEditing(emptyDraft(fromId));
  }, [canCompose, fromId]);

  const answer = useCallback<ComposeValue["answer"]>(
    async (mode, original) => {
      if (editing !== null || held) throw new Error(strings.compose.finishFirst);
      const { accountId, threadId, messageId } = original;
      const base = emptyDraft(accountId);
      const start = await mailComposePrefill(accountId, threadId, messageId, mode, base.draftKey);
      const draft: Draft = {
        ...base,
        ...start,
        // A reply starts empty. A forward shows the message it is passing on.
        body: mode === "forward" ? start.body : "",
        history: mode === "forward" ? "" : start.body,
        folded: mode !== "forward" && start.body !== "",
        // A forward starts a conversation of its own.
        replyTo: mode === "forward" ? null : { threadId, messageId },
        kind: mode === "forward" ? "forward" : "reply",
      };
      // Something may have been started while the original was loading.
      setEditing((current) => current ?? draft);
    },
    [editing, held],
  );

  const editDraft = useCallback<ComposeValue["editDraft"]>(
    async (accountId, messageId) => {
      if (editing !== null || held) throw new Error(strings.compose.finishFirst);
      const start = emptyDraft(accountId);
      const found = await mailDraftOpen(accountId, messageId, start.draftKey);
      setEditing((current) => current ?? { ...start, ...found, kind: "draft" });
    },
    [editing, held],
  );

  const deliver = useCallback(async (draft: Draft) => {
    setOutbox({ status: "sending", draft });
    try {
      const result = await mailSend(draft.accountId, outgoing(draft));
      // "Sent" only ever follows Gmail's own confirmation.
      setOutbox(
        result === "sent"
          ? { status: "sent" }
          : { status: "unknown", draft: { ...draft, mayHaveSent: true } },
      );
    } catch (e) {
      const message = e instanceof IpcError ? e.message : strings.compose.sendFailed;
      setOutbox({ status: "failed", draft, message });
    }
  }, []);

  function send(draft: Draft) {
    setEditing(null);
    if (undoSendSeconds === 0) void deliver(draft);
    else {
      // So that quitting during the delay leaves it in Drafts.
      if (draft.edited) void save(draft);
      const delaySeconds = undoSendSeconds;
      setOutbox({ status: "waiting", draft, secondsLeft: delaySeconds, delaySeconds });
    }
  }

  /** Rust holds attached files only while the window is open. */
  function leave(key: string) {
    mailDraftRelease(key).catch(() => undefined);
    setEditing(null);
  }

  /** Closes the window once Gmail has the draft; otherwise it stays open. */
  async function close() {
    if (!editing) return;
    if (!editing.edited) return leave(editing.draftKey);
    setClosing(true);
    const status = await save(editing);
    setClosing(false);
    if (status === "gmail") leave(editing.draftKey);
  }

  async function discard() {
    if (!editing) return;
    setDiscardError(null);
    // An untouched new message was never saved anywhere.
    if (editing.edited || editing.kind === "draft") {
      try {
        await mailDraftDiscard(editing.draftKey);
      } catch (e) {
        setDiscardError(e instanceof IpcError ? e.message : strings.compose.discardFailed);
        return;
      }
    }
    leave(editing.draftKey);
  }

  /** Back into the compose window: Undo, or fixing a message that failed. */
  function reopen() {
    if (!outbox || outbox.status === "sent" || outbox.status === "sending") return;
    setEditing(outbox.draft);
    setOutbox(null);
  }

  useEffect(() => {
    if (outbox?.status === "sent") {
      const timer = window.setTimeout(() => setOutbox(null), SENT_NOTICE_MS);
      return () => window.clearTimeout(timer);
    }
    if (outbox?.status !== "waiting") return;
    const timer = window.setTimeout(() => {
      if (outbox.secondsLeft <= 1) void deliver(outbox.draft);
      else setOutbox({ ...outbox, secondsLeft: outbox.secondsLeft - 1 });
    }, 1000);
    return () => window.clearTimeout(timer);
  }, [outbox, deliver]);

  useEffect(() => {
    const handle = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() !== "c" || e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.defaultPrevented || !canCompose) return;
      if (e.target instanceof Element && e.target.closest(TYPING)) return;
      e.preventDefault();
      compose();
    };
    window.addEventListener("keydown", handle);
    return () => window.removeEventListener("keydown", handle);
  }, [canCompose, compose]);

  const value = useMemo(
    () => ({ canCompose, blockedReason, compose, answer, editDraft }),
    [canCompose, blockedReason, compose, answer, editDraft],
  );

  return (
    <Context.Provider value={value}>
      {children}
      {editing ? (
        <ComposeWindow
          draft={editing}
          senders={senders}
          sendBlocked={held || closing}
          saveStatus={saveStatus}
          error={discardError}
          onChange={setEditing}
          onSend={send}
          onClose={() => void close()}
          onDiscard={() => void discard()}
        />
      ) : null}
      {outbox ? (
        <OutboxBar
          outbox={outbox}
          onReopen={reopen}
          onDismiss={() => setOutbox(null)}
          emailOf={(id) => accounts.find((a) => a.id === id)?.email ?? ""}
        />
      ) : null}
    </Context.Provider>
  );
}

export function useCompose(): ComposeValue {
  const value = useContext(Context);
  if (!value) throw new Error("useCompose must be used inside ComposeProvider");
  return value;
}
