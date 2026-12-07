import { call } from "./client";
import type { MailboxRef } from "./generated/MailboxRef";
import type { MailCursor } from "./generated/MailCursor";
import type { MailInfo } from "./generated/MailInfo";
import type { MailMessage } from "./generated/MailMessage";
import type { MailPage } from "./generated/MailPage";
import type { MailThread } from "./generated/MailThread";
import type { MailThreadSummary } from "./generated/MailThreadSummary";

export type {
  MailboxRef,
  MailCursor,
  MailInfo,
  MailMessage,
  MailPage,
  MailThread,
  MailThreadSummary,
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

export const mailOpenLink = (url: string) => call<null>("mail_open_link", { url });
