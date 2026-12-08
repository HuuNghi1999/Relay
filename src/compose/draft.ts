import type { MailReplyRef } from "../ipc/mail";

/** A message being written. Held in memory only until drafts exist (M4b). */
export interface Draft {
  /** Kept across retries so one message is never delivered twice. */
  clientId: string;
  accountId: number;
  to: string;
  cc: string;
  bcc: string;
  subject: string;
  body: string;
  replyTo: MailReplyRef | null;
  kind: "new" | "reply" | "forward";
  /** The user typed something worth asking about before discarding. */
  edited: boolean;
  /** A previous attempt ended without a clear answer. */
  mayHaveSent: boolean;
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

export const emptyDraft = (accountId: number): Draft => ({
  clientId: crypto.randomUUID(),
  accountId,
  to: "",
  cc: "",
  bcc: "",
  subject: "",
  body: "",
  replyTo: null,
  kind: "new",
  edited: false,
  mayHaveSent: false,
});
