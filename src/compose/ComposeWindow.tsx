import { Paperclip, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import type { AccountSummary } from "../ipc/accounts";
import { strings } from "../i18n/strings";
import { IpcError } from "../ipc/client";
import { mailFileAttach, mailFileRemove } from "../ipc/mail";
import { fileSize } from "../mail/format";
import { Banner } from "../ui/Banner";
import { Button } from "../ui/Button";
import { ConfirmDialog } from "../ui/ConfirmDialog";
import { canFold, changed, toggleHistory } from "./draft";
import type { Draft } from "./draft";
import { RecipientField } from "./RecipientField";
import { useContacts } from "./useContacts";
import type { SaveStatus } from "./useDraftSaving";

interface ComposeWindowProps {
  draft: Draft;
  /** Accounts that can send. */
  senders: readonly AccountSummary[];
  sendBlocked: boolean;
  saveStatus: SaveStatus;
  /** Why the draft could not be thrown away. */
  error: string | null;
  onChange: (draft: Draft) => void;
  onSend: (draft: Draft) => void;
  onClose: () => void;
  onDiscard: () => void;
}

/** Not modal: mail can still be read while writing. */
export function ComposeWindow({
  draft,
  senders,
  sendBlocked,
  saveStatus,
  error,
  onChange,
  onSend,
  onClose,
  onDiscard,
}: ComposeWindowProps) {
  const [copies, setCopies] = useState(draft.cc !== "" || draft.bcc !== "");
  const [asking, setAsking] = useState(false);
  const [attaching, setAttaching] = useState(false);
  const [fileError, setFileError] = useState<string | null>(null);
  const to = useRef<HTMLInputElement>(null);
  const body = useRef<HTMLTextAreaElement>(null);
  const contacts = useContacts(draft.accountId);
  const sender = senders.find((a) => a.id === draft.accountId);
  const addressed = [draft.to, draft.cc, draft.bcc].some((f) => f.includes("@"));
  const ready = addressed && sender !== undefined && !sendBlocked;

  // Where the writing starts: the recipients, or above the quoted message.
  const replying = useRef(draft.kind === "reply" || (draft.kind !== "new" && draft.to !== ""));
  useEffect(() => {
    if (replying.current) {
      body.current?.focus();
      body.current?.setSelectionRange(0, 0);
    } else {
      to.current?.focus();
    }
  }, []);

  const quoteLabel = draft.folded ? strings.compose.showQuoted : strings.compose.hideQuoted;

  const set = (patch: Partial<Draft>) => onChange(changed(draft, patch));

  async function files(change: () => Promise<Draft["files"]>) {
    setFileError(null);
    setAttaching(true);
    try {
      const list = await change();
      // Picking nothing is not an edit.
      const same =
        list.length === draft.files.length && list.every((f, i) => f.id === draft.files[i]?.id);
      if (!same) set({ files: list });
    } catch (e) {
      setFileError(e instanceof IpcError ? e.message : strings.compose.attachFailed);
    } finally {
      setAttaching(false);
    }
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey) && ready && !asking) {
      e.preventDefault();
      onSend(draft);
    }
  }

  const field = (name: "to" | "cc" | "bcc", label: string) => (
    <RecipientField
      label={label}
      value={draft[name]}
      contacts={contacts}
      inputRef={name === "to" ? to : undefined}
      onChange={(value) => set({ [name]: value })}
    />
  );

  const title = {
    new: strings.compose.newMessage,
    reply: strings.compose.reply,
    forward: strings.compose.forward,
    draft: strings.compose.draft,
  }[draft.kind];

  return (
    <div className="rl-compose" role="dialog" aria-label={title} onKeyDown={onKeyDown}>
      <h2 className="rl-title-md rl-compose__title">{title}</h2>

      {draft.mayHaveSent ? <Banner tone="warning">{strings.compose.mayHaveSent}</Banner> : null}
      {sender ? null : <Banner tone="error">{strings.compose.senderUnavailable}</Banner>}
      {draft.recovered ? <Banner>{strings.compose.recovered}</Banner> : null}
      {draft.formatted ? <Banner tone="warning">{strings.compose.formattingLost}</Banner> : null}
      {saveStatus === "local" ? (
        <Banner tone="warning">{strings.compose.savedLocally}</Banner>
      ) : null}
      {saveStatus === "local" && draft.files.length > 0 ? (
        <Banner tone="warning">{strings.compose.filesNotKept}</Banner>
      ) : null}
      {saveStatus === "failed" ? <Banner tone="error">{strings.compose.notSaved}</Banner> : null}
      {fileError ? <Banner tone="error">{fileError}</Banner> : null}
      {error ? <Banner tone="error">{error}</Banner> : null}

      {/* The sending account is always named. A reply keeps the conversation's own. */}
      <label className="rl-compose__field">
        <span className="rl-body-sm rl-muted">{strings.compose.from}</span>
        {draft.kind === "new" ? (
          <select
            value={draft.accountId}
            onChange={(e) => set({ accountId: Number(e.target.value) })}
          >
            {senders.map((a) => (
              <option key={a.id} value={a.id}>
                {a.email}
              </option>
            ))}
          </select>
        ) : (
          <output className="rl-body-md">{sender?.email}</output>
        )}
      </label>
      {field("to", strings.compose.to)}
      {copies ? (
        <>
          {field("cc", strings.compose.cc)}
          {field("bcc", strings.compose.bcc)}
        </>
      ) : (
        <button
          type="button"
          className="rl-compose__copies rl-body-sm"
          onClick={() => setCopies(true)}
        >
          {strings.compose.addCopies}
        </button>
      )}
      <label className="rl-compose__field">
        <span className="rl-body-sm rl-muted">{strings.compose.subject}</span>
        <input value={draft.subject} onChange={(e) => set({ subject: e.target.value })} />
      </label>

      {/* One box, so the folded history reads as part of the message. */}
      <div className="rl-compose__editor">
        <textarea
          ref={body}
          className="rl-compose__body rl-body-md"
          aria-label={strings.compose.message}
          value={draft.body}
          onChange={(e) => set({ body: e.target.value })}
        />
        {draft.folded || canFold(draft) ? (
          <button
            type="button"
            className="rl-compose__quote"
            aria-label={quoteLabel}
            aria-expanded={!draft.folded}
            title={quoteLabel}
            onClick={() => {
              onChange(toggleHistory(draft));
              body.current?.focus();
            }}
          >
            •••
          </button>
        ) : null}
      </div>

      {draft.files.length > 0 ? (
        <ul className="rl-attachments" aria-label={strings.compose.attached}>
          {draft.files.map((f) => (
            <li key={f.id} className="rl-chip">
              <Paperclip size={13} aria-hidden="true" /> {f.name} · {fileSize(f.size)}
              <button
                type="button"
                className="rl-chip__remove"
                aria-label={strings.compose.removeFile(f.name)}
                disabled={attaching}
                onClick={() => void files(() => mailFileRemove(draft.draftKey, f.id))}
              >
                <X size={13} aria-hidden="true" />
              </button>
            </li>
          ))}
        </ul>
      ) : null}

      <p className="rl-body-sm rl-muted rl-compose__note">
        {saveStatus === "saving" ? strings.compose.saving : ""}
        {saveStatus === "gmail" ? strings.compose.saved : ""}
      </p>

      <div className="rl-compose__actions">
        <Button variant="primary" disabled={!ready} onClick={() => onSend(draft)}>
          {strings.compose.send}
        </Button>
        <Button
          variant="ghost"
          icon={<Paperclip size={16} />}
          disabled={attaching}
          onClick={() => void files(() => mailFileAttach(draft.draftKey))}
        >
          {strings.compose.attach}
        </Button>
        <Button variant="ghost" onClick={onClose}>
          {strings.compose.close}
        </Button>
        <Button
          variant="ghost"
          onClick={() => (draft.edited || draft.kind === "draft" ? setAsking(true) : onDiscard())}
        >
          {strings.compose.discard}
        </Button>
      </div>

      <ConfirmDialog
        open={asking}
        destructive
        title={strings.compose.discardTitle}
        description={strings.compose.discardBody}
        confirmLabel={strings.compose.discard}
        onCancel={() => setAsking(false)}
        onConfirm={() => {
          setAsking(false);
          onDiscard();
        }}
      />
    </div>
  );
}
