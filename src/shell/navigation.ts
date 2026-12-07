import { Archive, Clock, File, Inbox, Send, Star, Trash2, TriangleAlert } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { strings } from "../i18n/strings";

export type MailboxId =
  "inbox" | "starred" | "snoozed" | "sent" | "drafts" | "archive" | "spam" | "trash";

export type View =
  | { kind: "mailbox"; id: MailboxId }
  | { kind: "label"; accountId: number; id: string; name: string }
  | { kind: "settings" }
  | { kind: "diagnostics" };

export const DEFAULT_VIEW: View = { kind: "mailbox", id: "inbox" };

export interface MailboxEntry {
  id: MailboxId;
  label: string;
  icon: LucideIcon;
}

/** Mailbox order follows the design's left navigation. */
export const MAILBOXES: readonly MailboxEntry[] = [
  { id: "inbox", label: strings.nav.inbox, icon: Inbox },
  { id: "starred", label: strings.nav.starred, icon: Star },
  { id: "snoozed", label: strings.nav.snoozed, icon: Clock },
  { id: "sent", label: strings.nav.sent, icon: Send },
  { id: "drafts", label: strings.nav.drafts, icon: File },
  { id: "archive", label: strings.nav.archive, icon: Archive },
  { id: "spam", label: strings.nav.spam, icon: TriangleAlert },
  { id: "trash", label: strings.nav.trash, icon: Trash2 },
];

export function sameView(a: View, b: View): boolean {
  if (a.kind !== b.kind) return false;
  if (a.kind === "mailbox" && b.kind === "mailbox") return a.id === b.id;
  if (a.kind === "label" && b.kind === "label") return a.accountId === b.accountId && a.id === b.id;
  return true;
}

export function mailboxLabel(id: MailboxId): string {
  return MAILBOXES.find((m) => m.id === id)?.label ?? strings.nav.inbox;
}
