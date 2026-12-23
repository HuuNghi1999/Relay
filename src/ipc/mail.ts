import { call } from "./client";
import type { ComposeMode } from "./generated/ComposeMode";
import type { DraftSaved } from "./generated/DraftSaved";
import type { MailOpenedDraft } from "./generated/MailOpenedDraft";
import type { MailRecoveredDraft } from "./generated/MailRecoveredDraft";
import type { InboxCategory } from "./generated/InboxCategory";
import type { MailOutgoing } from "./generated/MailOutgoing";
import type { MailPrefill } from "./generated/MailPrefill";
import type { MailReplyRef } from "./generated/MailReplyRef";
import type { SendResult } from "./generated/SendResult";
import type { MailboxRef } from "./generated/MailboxRef";
import type { MailCategoryCount } from "./generated/MailCategoryCount";
import type { MailContact } from "./generated/MailContact";
import type { MailCursor } from "./generated/MailCursor";
import type { MailInfo } from "./generated/MailInfo";
import type { MailMessage } from "./generated/MailMessage";
import type { MailPage } from "./generated/MailPage";
import type { MailThread } from "./generated/MailThread";
import type { MailAttachment } from "./generated/MailAttachment";
import type { MailFile } from "./generated/MailFile";
import type { MailThreadSummary } from "./generated/MailThreadSummary";
import type { ThreadAction } from "./generated/ThreadAction";

export type {
  ComposeMode,
  DraftSaved,
  MailOpenedDraft,
  MailRecoveredDraft,
  MailOutgoing,
  MailPrefill,
  MailReplyRef,
  SendResult,
  MailboxRef,
  MailCategoryCount,
  MailContact,
  MailCursor,
  MailAttachment,
  MailFile,
  MailInfo,
  MailMessage,
  MailPage,
  MailThread,
  MailThreadSummary,
  ThreadAction,
};

/** `accountId` null means All Inboxes; `cursors` null means the first page. */
export const mailThreadsList = (
  accountId: number | null,
  mailboxRef: MailboxRef,
  cursors: MailCursor[] | null,
) => call<MailPage>("mail_threads_list", { accountId, mailboxRef, cursors });

export const mailThreadGet = (
  accountId: number,
  threadId: string,
  showImagesFor: string[],
  refresh: boolean,
) => call<MailThread>("mail_thread_get", { accountId, threadId, showImagesFor, refresh });

export const mailInfo = (accountId: number | null) => call<MailInfo>("mail_info", { accountId });

export const mailCategoryCounts = (accountId: number | null, hidden: InboxCategory[]) =>
  call<MailCategoryCount[]>("mail_category_counts", { accountId, hidden });

export const mailThreadAct = (accountId: number, threadId: string, action: ThreadAction) =>
  call<null>("mail_thread_act", { accountId, threadId, action });

export const mailThreadLabels = (
  accountId: number,
  threadId: string,
  add: string[],
  remove: string[],
) => call<null>("mail_thread_labels", { accountId, threadId, add, remove });

export const mailThreadSetCategory = (
  accountId: number,
  threadId: string,
  category: InboxCategory,
) => call<null>("mail_thread_set_category", { accountId, threadId, category });

export const mailComposePrefill = (
  accountId: number,
  threadId: string,
  messageId: string,
  mode: ComposeMode,
  draftKey: string,
) => call<MailPrefill>("mail_compose_prefill", { accountId, threadId, messageId, mode, draftKey });

export const mailSend = (accountId: number, message: MailOutgoing) =>
  call<SendResult>("mail_send", { accountId, message });

export const mailDraftSave = (accountId: number, message: MailOutgoing) =>
  call<DraftSaved>("mail_draft_save", { accountId, message });

export const mailDraftDiscard = (draftKey: string) =>
  call<null>("mail_draft_discard", { draftKey });

export const mailDraftOpen = (accountId: number, messageId: string, draftKey: string) =>
  call<MailOpenedDraft>("mail_draft_open", { accountId, messageId, draftKey });

export const mailDraftRecover = () => call<MailRecoveredDraft | null>("mail_draft_recover");

export interface AttachmentSaved {
  cancelled: boolean;
  filename: string;
}

/** Rust asks where to save, then fetches and writes the file. */
export const mailAttachmentSave = (
  accountId: number,
  threadId: string,
  messageId: string,
  index: number,
  filename: string,
) =>
  call<AttachmentSaved>("mail_attachment_save", {
    accountId,
    threadId,
    messageId,
    index,
    filename,
  });

/** Rust opens the file dialog and reads the files; this is what is attached now. */
export const mailFileAttach = (draftKey: string) =>
  call<MailFile[]>("mail_file_attach", { draftKey });

export const mailFileRemove = (draftKey: string, fileId: string) =>
  call<MailFile[]>("mail_file_remove", { draftKey, fileId });

/** The window closed: Rust drops the files it holds for this message. */
export const mailDraftRelease = (draftKey: string) =>
  call<null>("mail_draft_release", { draftKey });

export const mailAttachmentOpen = (
  accountId: number,
  threadId: string,
  messageId: string,
  index: number,
  filename: string,
) => call<null>("mail_attachment_open", { accountId, threadId, messageId, index, filename });

export const mailOpenLink = (url: string) => call<null>("mail_open_link", { url });

/** People from the account's recent mail, best guesses first. */
export const mailContacts = (accountId: number) =>
  call<MailContact[]>("mail_contacts", { accountId });
