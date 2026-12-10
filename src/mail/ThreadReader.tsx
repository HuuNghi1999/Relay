import {
  Archive,
  ArrowLeft,
  Forward,
  Inbox,
  Mail,
  Paperclip,
  PencilLine,
  Reply,
  ReplyAll,
  ShieldAlert,
  ShieldCheck,
  Star,
  Trash2,
  Undo2,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { AccountDot } from "../accounts/AccountDot";
import { useCompose } from "../compose/ComposeProvider";
import { strings } from "../i18n/strings";
import { IpcError } from "../ipc/client";
import { mailAttachmentOpen, mailAttachmentSave, mailOpenLink, mailThreadGet } from "../ipc/mail";
import type { ComposeMode } from "../ipc/mail";
import type { MailAttachment, MailThread, ThreadAction } from "../ipc/mail";
import { Banner } from "../ui/Banner";
import { Button } from "../ui/Button";
import { ConfirmDialog } from "../ui/ConfirmDialog";
import { ErrorState, LoadingState } from "../ui/StateView";
import { closesReader, doing, labelsAfter, perform } from "./actions";
import type { Change, Target } from "./actions";
import { ChangeMenus } from "./ChangeMenus";
import { fileSize, fullDate } from "./format";
import { MessageFrame } from "./MessageFrame";

interface ThreadReaderProps {
  accountId: number;
  accountEmail: string;
  threadId: string;
  onBack: () => void;
  /** Called after Gmail accepted a change, with the conversation as it was. */
  onActed: (change: Change, before: Target) => void;
}

const asTarget = (t: MailThread): Target => ({
  accountId: t.accountId,
  id: t.id,
  unread: t.unread,
  starred: t.starred,
  labels: t.labels,
});

/** Spam links are already removed in Rust; this also ignores any click. */
const ignoreLink = () => undefined;

type State =
  | { status: "loading" }
  | { status: "failed"; message: string }
  | { status: "ready"; thread: MailThread };

export function ThreadReader({
  accountId,
  accountEmail,
  threadId,
  onBack,
  onActed,
}: ThreadReaderProps) {
  const [state, setState] = useState<State>({ status: "loading" });
  const [images, setImages] = useState<string[]>([]);
  const [attempt, setAttempt] = useState(0);
  const [link, setLink] = useState<string | null>(null);
  const [linkError, setLinkError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [riskyFile, setRiskyFile] = useState<{
    messageId: string;
    index: number;
    file: MailAttachment;
  } | null>(null);
  const [saving, setSaving] = useState<string | null>(null);
  const [saved, setSaved] = useState<string | null>(null);
  const markedRead = useRef(false);
  const { answer, editDraft } = useCompose();
  const acted = useRef(onActed);
  useEffect(() => {
    acted.current = onActed;
  });

  useEffect(() => {
    let cancelled = false;
    // A fresh copy on open and on retry; opting into images reuses it.
    mailThreadGet(accountId, threadId, images, images.length === 0)
      .then((thread) => {
        if (cancelled) return;
        setState({ status: "ready", thread });
        if (!thread.unread || markedRead.current) return;
        // Opening an unread conversation marks it read (OPEN_QUESTIONS.md §13).
        markedRead.current = true;
        perform(thread, doing("mark_read"))
          .then(() => acted.current(doing("mark_read"), asTarget(thread)))
          .catch((e: unknown) => {
            setActionError(e instanceof IpcError ? e.message : strings.mail.actionFailed);
          });
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        const message = e instanceof IpcError ? e.message : strings.mail.loadFailed;
        setState({ status: "failed", message });
      });
    return () => {
      cancelled = true;
    };
  }, [accountId, threadId, images, attempt]);

  async function act(change: Change, before: MailThread) {
    setBusy(true);
    setActionError(null);
    try {
      await perform(before, change);
      if (!closesReader(change)) {
        const labels = labelsAfter(before.labels, change);
        const starred = labels.includes("STARRED");
        setState({ status: "ready", thread: { ...before, labels, starred } });
      }
      onActed(change, asTarget(before));
    } catch (e) {
      setActionError(e instanceof IpcError ? e.message : strings.mail.actionFailed);
    } finally {
      setBusy(false);
    }
  }

  async function saveFile(messageId: string, index: number, file: MailAttachment) {
    setRiskyFile(null);
    setSaved(null);
    setActionError(null);
    setSaving(`${messageId}-${index}`);
    try {
      const done = await mailAttachmentSave(accountId, threadId, messageId, index, file.filename);
      if (!done.cancelled) setSaved(strings.mail.attachmentSaved(done.filename));
    } catch (e) {
      setActionError(e instanceof IpcError ? e.message : strings.mail.actionFailed);
    } finally {
      setSaving(null);
    }
  }

  async function openFile(messageId: string, index: number, file: MailAttachment) {
    setSaved(null);
    setActionError(null);
    setSaving(`${messageId}-${index}`);
    try {
      await mailAttachmentOpen(accountId, threadId, messageId, index, file.filename);
    } catch (e) {
      setActionError(e instanceof IpcError ? e.message : strings.mail.actionFailed);
    } finally {
      setSaving(null);
    }
  }

  async function compose(start: () => Promise<void>) {
    setActionError(null);
    try {
      await start();
    } catch (e) {
      setActionError(e instanceof Error ? e.message : strings.compose.startFailed);
    }
  }

  /** The newest message that was actually sent: a draft is not answered. */
  const answerable = (thread: MailThread) => [...thread.messages].reverse().find((m) => !m.draft);

  /** Answers it, always from the account that holds the conversation. */
  async function write(mode: ComposeMode, thread: MailThread) {
    const last = answerable(thread);
    if (last) await compose(() => answer(mode, { accountId, threadId, messageId: last.id }));
  }

  function toolbar(thread: MailThread) {
    const button = (action: ThreadAction, label: string, icon: ReactNode) => (
      <Button
        variant="ghost"
        icon={icon}
        disabled={busy}
        onClick={() => void act(doing(action), thread)}
      >
        {label}
      </Button>
    );
    return (
      <div className="rl-reader__actions" role="toolbar" aria-label={strings.mail.toolbar}>
        {thread.spam ? button("not_spam", strings.mail.notSpam, <ShieldCheck size={16} />) : null}
        {thread.spam || thread.trashed
          ? null
          : thread.inInbox
            ? button("archive", strings.mail.archive, <Archive size={16} />)
            : button("move_to_inbox", strings.mail.moveToInbox, <Inbox size={16} />)}
        {thread.starred
          ? button("unstar", strings.mail.unstar, <Star size={16} className="rl-star" />)
          : button("star", strings.mail.star, <Star size={16} />)}
        {button("mark_unread", strings.mail.markUnread, <Mail size={16} />)}
        {thread.spam || thread.trashed
          ? null
          : button("report_spam", strings.mail.reportSpam, <ShieldAlert size={16} />)}
        {thread.trashed
          ? button("untrash", strings.mail.untrash, <Undo2 size={16} />)
          : button("trash", strings.mail.trash, <Trash2 size={16} />)}
        <ChangeMenus
          targets={[asTarget(thread)]}
          disabled={busy}
          onChange={(change) => void act(change, thread)}
        />
      </div>
    );
  }

  async function open(url: string) {
    setLink(null);
    setLinkError(null);
    try {
      await mailOpenLink(url);
    } catch (e) {
      setLinkError(e instanceof IpcError ? e.message : strings.mail.linkFailed);
    }
  }

  return (
    <article className="rl-reader">
      {/* Stays in view while a long message scrolls under it. */}
      <div className="rl-reader__sticky">
        <div className="rl-reader__bar">
          <Button variant="ghost" icon={<ArrowLeft size={16} />} onClick={onBack}>
            {strings.mail.back}
          </Button>
          <span className="rl-account-label rl-body-sm rl-muted">
            <AccountDot accountId={accountId} />
            {accountEmail}
          </span>
        </div>

        {state.status === "ready" ? toolbar(state.thread) : null}
      </div>

      {linkError ? <Banner tone="error">{linkError}</Banner> : null}
      {actionError ? <Banner tone="error">{actionError}</Banner> : null}
      {saved ? <Banner>{saved}</Banner> : null}

      {state.status === "loading" ? <LoadingState title={strings.mail.loadingThread} /> : null}
      {state.status === "failed" ? (
        <ErrorState
          title={strings.mail.loadFailed}
          description={state.message}
          action={
            <Button
              onClick={() => {
                setState({ status: "loading" });
                setAttempt((a) => a + 1);
              }}
            >
              {strings.common.retry}
            </Button>
          }
        />
      ) : null}

      {state.status === "ready" ? (
        <>
          <h2 className="rl-headline-lg rl-reader__subject">
            {state.thread.subject || strings.mail.noSubject}
          </h2>
          {state.thread.messages.map((m) => {
            const sender = m.from.name || m.from.email;
            return (
              <section key={m.id} className="rl-message" aria-label={strings.mail.from(sender)}>
                <header className="rl-message__head">
                  <div>
                    <span className="rl-title-md">{sender}</span>{" "}
                    {/* The address is always shown: display names can be faked. */}
                    <span className="rl-body-sm rl-muted">&lt;{m.from.email}&gt;</span>
                    <div className="rl-body-sm rl-muted">
                      {strings.mail.to([...m.to, ...m.cc].map((a) => a.email).join(", "))}
                    </div>
                  </div>
                  <span className="rl-mono-sm rl-muted">{fullDate(m.dateMs)}</span>
                </header>
                {m.spam ? (
                  <Banner tone="warning">
                    <strong className="rl-title-md">{strings.mail.spamWarningTitle}</strong>
                    <br />
                    {strings.mail.spamWarningBody} {strings.mail.notSpamHint}
                  </Banner>
                ) : null}
                {!m.spam && !m.imagesAllowed && m.blockedRemoteImages > 0 ? (
                  <Banner
                    action={
                      <Button onClick={() => setImages((ids) => [...ids, m.id])}>
                        {strings.mail.loadImages}
                      </Button>
                    }
                  >
                    {strings.mail.imagesBlocked(m.blockedRemoteImages)}
                  </Banner>
                ) : null}
                {m.draft && !m.spam ? (
                  <Banner
                    action={
                      <Button
                        icon={<PencilLine size={16} />}
                        onClick={() => void compose(() => editDraft(accountId, m.id))}
                      >
                        {strings.compose.editDraft}
                      </Button>
                    }
                  >
                    {strings.compose.draft}
                  </Banner>
                ) : null}
                <MessageFrame
                  html={m.html}
                  allowRemoteImages={!m.spam && m.imagesAllowed}
                  foldHistory={!m.spam}
                  title={strings.mail.messageBody(sender)}
                  onLink={m.spam ? ignoreLink : setLink}
                />
                {m.attachments.length > 0 ? (
                  <ul className="rl-attachments" aria-label={strings.mail.attachments}>
                    {m.attachments.map((a, i) => (
                      <li key={`${a.filename}-${i}`} className="rl-attachment">
                        <button
                          type="button"
                          className="rl-chip rl-chip--button"
                          disabled={m.spam || saving !== null}
                          title={m.spam ? strings.mail.attachmentSpam : undefined}
                          aria-label={strings.mail.saveAttachment(a.filename)}
                          onClick={() =>
                            a.risky
                              ? setRiskyFile({ messageId: m.id, index: i, file: a })
                              : void saveFile(m.id, i, a)
                          }
                        >
                          <Paperclip size={13} aria-hidden="true" /> {a.filename} ·{" "}
                          {fileSize(a.size)}
                          {saving === `${m.id}-${i}` ? ` · ${strings.mail.savingAttachment}` : ""}
                        </button>
                        {a.openable ? (
                          <button
                            type="button"
                            className="rl-chip rl-chip--button"
                            disabled={m.spam || saving !== null}
                            aria-label={strings.mail.openAttachment(a.filename)}
                            onClick={() => void openFile(m.id, i, a)}
                          >
                            {strings.mail.openAttachmentShort}
                          </button>
                        ) : null}
                      </li>
                    ))}
                  </ul>
                ) : null}
              </section>
            );
          })}
          {state.thread.spam || !answerable(state.thread) ? null : (
            <div className="rl-reader__actions">
              {(
                [
                  ["reply", strings.compose.reply, <Reply key="i" size={16} />],
                  ["reply_all", strings.compose.replyAll, <ReplyAll key="i" size={16} />],
                  ["forward", strings.compose.forward, <Forward key="i" size={16} />],
                ] as const
              ).map(([mode, label, icon]) => (
                <Button
                  key={mode}
                  icon={icon}
                  onClick={() => state.status === "ready" && void write(mode, state.thread)}
                >
                  {label}
                </Button>
              ))}
            </div>
          )}
        </>
      ) : null}

      <ConfirmDialog
        open={riskyFile !== null}
        title={strings.mail.attachmentRiskTitle}
        description={riskyFile ? strings.mail.attachmentRisk(riskyFile.file.filename) : ""}
        confirmLabel={strings.mail.attachmentSave}
        onCancel={() => setRiskyFile(null)}
        onConfirm={() => {
          if (riskyFile) void saveFile(riskyFile.messageId, riskyFile.index, riskyFile.file);
        }}
      />
      <ConfirmDialog
        open={link !== null}
        title={strings.mail.openLinkTitle}
        description={link ?? ""}
        confirmLabel={strings.mail.openLink}
        onCancel={() => setLink(null)}
        onConfirm={() => {
          if (link) void open(link);
        }}
      />
    </article>
  );
}
