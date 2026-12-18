import type { MailFile, MailOutgoing, MailReplyRef } from "../ipc/mail";

/** A message being written. Saved to Gmail Drafts as it changes. */
export interface Draft {
  /** Kept across retries so one message is never delivered twice. */
  clientId: string;
  /** Names the Gmail draft, and unlike `clientId` never changes. */
  draftKey: string;
  accountId: number;
  to: string;
  cc: string;
  bcc: string;
  subject: string;
  body: string;
  /** A reply's quoted history as it was filled in, or "" without one. */
  history: string;
  /** The history is out of sight, not in `body`. It is still sent. */
  folded: boolean;
  replyTo: MailReplyRef | null;
  /** Held by Rust until the message goes out; the page only knows names. */
  files: MailFile[];
  kind: MailOutgoing["kind"];
  /** The user typed something worth asking about before discarding. */
  edited: boolean;
  /** A previous attempt ended without a clear answer. */
  mayHaveSent: boolean;
  /** Reopened from a Gmail draft with formatting, which saving here drops. */
  formatted: boolean;
  /** Restored from the copy kept on this computer. */
  recovered: boolean;
}

export type Outbox =
  | { status: "waiting"; draft: Draft; secondsLeft: number; delaySeconds: number }
  | { status: "sending"; draft: Draft }
  | { status: "sent" }
  | { status: "failed"; draft: Draft; message: string }
  | { status: "unknown"; draft: Draft };

/**
 * An edit by the user. After an unclear attempt the changed text is a new
 * message: under the old id, finding the first one in Sent would report the
 * edit as sent when it never left.
 */
export const changed = (draft: Draft, patch: Partial<Draft>): Draft => ({
  ...draft,
  ...patch,
  edited: true,
  clientId: draft.mayHaveSent ? crypto.randomUUID() : draft.clientId,
});

/** What is sent: the text written, then any folded history. */
export const fullBody = ({ body, history, folded }: Draft): string =>
  folded ? body.trimEnd() + history : body;

/** Only while the history is still there untouched, at the end. */
export const canFold = ({ body, history, folded }: Draft): boolean =>
  !folded && history !== "" && body.endsWith(history);

/** Folds or unfolds. The message is the same, so this is not an edit. */
export const toggleHistory = (draft: Draft): Draft => {
  if (draft.folded) return { ...draft, body: fullBody(draft), folded: false };
  if (!canFold(draft)) return draft;
  return { ...draft, body: draft.body.slice(0, -draft.history.length), folded: true };
};

/** The message as Rust takes it, for saving and for sending. */
export const outgoing = (draft: Draft): MailOutgoing => ({
  clientId: draft.clientId,
  draftKey: draft.draftKey,
  kind: draft.kind,
  to: draft.to,
  cc: draft.cc,
  bcc: draft.bcc,
  subject: draft.subject,
  body: fullBody(draft),
  replyTo: draft.replyTo,
});

export const emptyDraft = (accountId: number): Draft => ({
  clientId: crypto.randomUUID(),
  draftKey: crypto.randomUUID(),
  accountId,
  to: "",
  cc: "",
  bcc: "",
  subject: "",
  body: "",
  history: "",
  folded: false,
  replyTo: null,
  files: [],
  kind: "new",
  edited: false,
  mayHaveSent: false,
  formatted: false,
  recovered: false,
});
