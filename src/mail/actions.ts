import { strings } from "../i18n/strings";
import { mailThreadAct, mailThreadLabels, mailThreadSetCategory } from "../ipc/mail";
import type { MailboxRef, MailThreadSummary, ThreadAction } from "../ipc/mail";
import type { InboxCategory } from "../ipc/settings";

/** Anything the user can do to a conversation. */
export type Change =
  | { kind: "action"; action: ThreadAction }
  | { kind: "label"; labelId: string; add: boolean }
  | { kind: "category"; category: InboxCategory };

export const doing = (action: ThreadAction): Change => ({ kind: "action", action });

/** A conversation as it currently is, enough to change it and to undo that. */
export interface Target {
  accountId: number;
  id: string;
  unread: boolean;
  starred: boolean;
  labels: string[];
}

/** A change made here that rows already on screen must reflect. */
export interface RowEdit {
  unread?: boolean;
  starred?: boolean;
  labels?: string[];
  /** The conversation no longer belongs to the mailbox being shown. */
  gone?: boolean;
  /** Only this Inbox tab shows it now. */
  movedTo?: InboxCategory;
}

export type RowEdits = Readonly<Record<string, RowEdit>>;

export const rowKey = (t: { accountId: number; id: string }) => `${t.accountId}:${t.id}`;

const CATEGORY_LABELS: Record<InboxCategory, string> = {
  primary: "CATEGORY_PERSONAL",
  promotions: "CATEGORY_PROMOTIONS",
  social: "CATEGORY_SOCIAL",
  updates: "CATEGORY_UPDATES",
  forums: "CATEGORY_FORUMS",
};

export function categoryOf(labels: readonly string[]): InboxCategory {
  const found = (Object.keys(CATEGORY_LABELS) as InboxCategory[]).find((c) =>
    labels.includes(CATEGORY_LABELS[c]),
  );
  return found ?? "primary";
}

export function perform(target: { accountId: number; id: string }, change: Change) {
  const { accountId, id } = target;
  switch (change.kind) {
    case "action":
      return mailThreadAct(accountId, id, change.action);
    case "label":
      return mailThreadLabels(
        accountId,
        id,
        change.add ? [change.labelId] : [],
        change.add ? [] : [change.labelId],
      );
    case "category":
      return mailThreadSetCategory(accountId, id, change.category);
  }
}

/** True when the conversation is already in the state the change would give. */
export function alreadyDone(target: Target, change: Change): boolean {
  const has = (label: string) => target.labels.includes(label);
  if (change.kind === "label") return has(change.labelId) === change.add;
  if (change.kind === "category") return categoryOf(target.labels) === change.category;
  switch (change.action) {
    case "mark_read":
      return !target.unread;
    case "mark_unread":
      return target.unread;
    case "star":
      return target.starred;
    case "unstar":
      return !target.starred;
    case "archive":
      return !has("INBOX");
    case "move_to_inbox":
      return has("INBOX");
    default:
      return false;
  }
}

/** Labels to add and remove, mirroring what Gmail does for each action. */
const ACTION_LABELS: Record<ThreadAction, [string[], string[]]> = {
  mark_read: [[], ["UNREAD"]],
  mark_unread: [["UNREAD"], []],
  star: [["STARRED"], []],
  unstar: [[], ["STARRED"]],
  archive: [[], ["INBOX"]],
  move_to_inbox: [["INBOX"], []],
  report_spam: [["SPAM"], ["INBOX"]],
  not_spam: [["INBOX"], ["SPAM"]],
  trash: [["TRASH"], []],
  untrash: [[], ["TRASH"]],
};

export function labelsAfter(labels: readonly string[], change: Change): string[] {
  const [add, remove]: [string[], string[]] =
    change.kind === "action"
      ? ACTION_LABELS[change.action]
      : change.kind === "label"
        ? change.add
          ? [[change.labelId], []]
          : [[], [change.labelId]]
        : [[CATEGORY_LABELS[change.category]], Object.values(CATEGORY_LABELS)];
  return [...new Set([...labels.filter((l) => !remove.includes(l)), ...add])];
}

function leaves(action: ThreadAction, mailbox: MailboxRef): boolean {
  const kind = mailbox.kind;
  switch (action) {
    case "unstar":
      return kind === "starred";
    case "archive":
      return kind === "inbox" || kind === "category";
    case "move_to_inbox":
      return kind === "archive";
    case "report_spam":
      return kind !== "spam";
    case "not_spam":
      return kind === "spam";
    case "trash":
      return kind !== "trash";
    case "untrash":
      return kind === "trash";
    default:
      return false;
  }
}

/** What a successful change does to its row in this mailbox. */
export function editFor(change: Change, mailbox: MailboxRef, before: Target): RowEdit {
  const labels = labelsAfter(before.labels, change);
  if (change.kind === "category") return { labels, movedTo: change.category };
  if (change.kind === "label") {
    return { labels, gone: mailbox.kind === "label" && !labels.includes(mailbox.id) };
  }
  const edit: RowEdit = { labels, gone: leaves(change.action, mailbox) };
  if (change.action === "mark_read") edit.unread = false;
  if (change.action === "mark_unread") edit.unread = true;
  if (change.action === "star") edit.starred = true;
  if (change.action === "unstar") edit.starred = false;
  return edit;
}

/** Changes after which the reader closes, as the conversation has been dealt with. */
export const closesReader = (change: Change) =>
  change.kind === "action" && !["mark_read", "star", "unstar"].includes(change.action);

/** The changes that put a conversation back, in order; null when not offered. */
export function undoFor(change: Change, before: Target): Change[] | null {
  if (change.kind === "category") {
    return [{ kind: "category", category: categoryOf(before.labels) }];
  }
  if (change.kind === "label") return null;
  const inInbox = before.labels.includes("INBOX");
  switch (change.action) {
    case "archive":
      return [doing("move_to_inbox")];
    case "move_to_inbox":
      return [doing("archive")];
    case "report_spam":
      return inInbox ? [doing("not_spam")] : [doing("not_spam"), doing("archive")];
    case "not_spam":
      return [doing("report_spam")];
    case "trash":
      // Leaving Trash does not by itself return a conversation to the Inbox.
      return inInbox ? [doing("untrash"), doing("move_to_inbox")] : [doing("untrash")];
    case "untrash":
      return [doing("trash")];
    default:
      return null;
  }
}

/** What to say next to Undo after `count` conversations were changed. */
export function doneMessage(change: Change, count: number): string {
  if (change.kind === "category") {
    return strings.mail.movedToTab(count, strings.inbox.categories[change.category]);
  }
  const done = strings.mail.done;
  switch (change.kind === "action" ? change.action : null) {
    case "archive":
      return done.archive(count);
    case "move_to_inbox":
      return done.moveToInbox(count);
    case "report_spam":
      return done.reportSpam(count);
    case "not_spam":
      return done.notSpam(count);
    case "trash":
      return done.trash(count);
    case "untrash":
      return done.untrash(count);
    default:
      return "";
  }
}

export function targetOf(row: MailThreadSummary, edit: RowEdit | undefined): Target {
  return {
    accountId: row.accountId,
    id: row.id,
    unread: edit?.unread ?? row.unread,
    starred: edit?.starred ?? row.starred,
    labels: edit?.labels ?? row.labels,
  };
}

export function applyEdits(
  threads: readonly MailThreadSummary[],
  edits: RowEdits,
  mailbox: MailboxRef,
): MailThreadSummary[] {
  return threads.flatMap((t) => {
    const edit = edits[rowKey(t)];
    if (!edit) return [t];
    if (edit.gone) return [];
    if (edit.movedTo && mailbox.kind === "category" && mailbox.category !== edit.movedTo) return [];
    const { unread, starred, labels } = targetOf(t, edit);
    return [{ ...t, unread, starred, labels }];
  });
}
