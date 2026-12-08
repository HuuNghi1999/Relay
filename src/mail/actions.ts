import { strings } from "../i18n/strings";
import type { MailboxRef, MailThread, MailThreadSummary, ThreadAction } from "../ipc/mail";

/** A change made here that rows already on screen must reflect. */
export interface RowEdit {
  unread?: boolean;
  starred?: boolean;
  /** The conversation no longer belongs to the mailbox being shown. */
  gone?: boolean;
}

export type RowEdits = Readonly<Record<string, RowEdit>>;

export const rowKey = (t: { accountId: number; id: string }) => `${t.accountId}:${t.id}`;

/** What a successful action changes about its row in this mailbox. */
export function editFor(action: ThreadAction, mailbox: MailboxRef): RowEdit {
  const kind = mailbox.kind;
  switch (action) {
    case "mark_read":
      return { unread: false };
    case "mark_unread":
      return { unread: true };
    case "star":
      return { starred: true };
    case "unstar":
      return { starred: false, gone: kind === "starred" };
    case "archive":
      return { gone: kind === "inbox" || kind === "category" };
    case "move_to_inbox":
      return { gone: kind === "archive" };
    case "report_spam":
      return { gone: kind !== "spam" };
    case "not_spam":
      return { gone: kind === "spam" };
    case "trash":
      return { gone: kind !== "trash" };
    case "untrash":
      return { gone: kind === "trash" };
  }
}

/** Actions that close the reader, as the conversation has been dealt with. */
export const closesReader = (action: ThreadAction) =>
  action !== "mark_read" && action !== "star" && action !== "unstar";

export interface Undo {
  message: string;
  /** Run in order to put the conversation back. */
  actions: ThreadAction[];
}

/** `before` is the conversation as it was when the action was chosen. */
export function undoFor(action: ThreadAction, before: MailThread): Undo | null {
  const done = strings.mail.done;
  switch (action) {
    case "archive":
      return { message: done.archive, actions: ["move_to_inbox"] };
    case "move_to_inbox":
      return { message: done.moveToInbox, actions: ["archive"] };
    case "report_spam":
      return {
        message: done.reportSpam,
        actions: before.inInbox ? ["not_spam"] : ["not_spam", "archive"],
      };
    case "not_spam":
      return { message: done.notSpam, actions: ["report_spam"] };
    case "trash":
      // Leaving Trash does not by itself return a conversation to the Inbox.
      return {
        message: done.trash,
        actions: before.inInbox ? ["untrash", "move_to_inbox"] : ["untrash"],
      };
    case "untrash":
      return { message: done.untrash, actions: ["trash"] };
    default:
      return null;
  }
}

export function applyEdits(
  threads: readonly MailThreadSummary[],
  edits: RowEdits,
): MailThreadSummary[] {
  return threads.flatMap((t) => {
    const edit = edits[rowKey(t)];
    if (!edit) return [t];
    if (edit.gone) return [];
    return [{ ...t, unread: edit.unread ?? t.unread, starred: edit.starred ?? t.starred }];
  });
}
