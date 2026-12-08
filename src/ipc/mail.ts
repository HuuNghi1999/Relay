import { call } from "./client";
import type { ComposeMode } from "./generated/ComposeMode";
import type { InboxCategory } from "./generated/InboxCategory";
import type { MailOutgoing } from "./generated/MailOutgoing";
import type { MailPrefill } from "./generated/MailPrefill";
import type { MailReplyRef } from "./generated/MailReplyRef";
import type { SendResult } from "./generated/SendResult";
import type { MailboxRef } from "./generated/MailboxRef";
import type { MailCategoryCount } from "./generated/MailCategoryCount";
import type { MailCursor } from "./generated/MailCursor";
import type { MailInfo } from "./generated/MailInfo";
import type { MailMessage } from "./generated/MailMessage";
import type { MailPage } from "./generated/MailPage";
import type { MailThread } from "./generated/MailThread";
import type { MailThreadSummary } from "./generated/MailThreadSummary";
import type { ThreadAction } from "./generated/ThreadAction";

export type {
  ComposeMode,
  MailOutgoing,
  MailPrefill,
  MailReplyRef,
  SendResult,
  MailboxRef,
  MailCategoryCount,
  MailCursor,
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
) => call<MailPrefill>("mail_compose_prefill", { accountId, threadId, messageId, mode });

export const mailSend = (accountId: number, message: MailOutgoing) =>
  call<SendResult>("mail_send", { accountId, message });

export const mailOpenLink = (url: string) => call<null>("mail_open_link", { url });
