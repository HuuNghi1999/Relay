import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { call } from "./client";
import type { MailChanged } from "./generated/MailChanged";
import type { MailOpen } from "./generated/MailOpen";
import type { SyncStatus } from "./generated/SyncStatus";

export type { MailChanged, MailOpen, SyncStatus };

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null;

export function isMailChanged(v: unknown): v is MailChanged {
  return isObject(v) && typeof v.accountId === "number" && typeof v.newMail === "boolean";
}

export function isMailOpen(v: unknown): v is MailOpen {
  return (
    isObject(v) &&
    typeof v.accountId === "number" &&
    (v.threadId === null || typeof v.threadId === "string")
  );
}

export function isSyncStatus(v: unknown): v is SyncStatus {
  return (
    isObject(v) &&
    typeof v.checkedAtMs === "number" &&
    typeof v.accounts === "number" &&
    typeof v.failing === "number"
  );
}

/** Asks Rust to check Gmail soon instead of on its timer. */
export const syncNow = () => call<null>("sync_now");

/** Background sync saw changes in an account's mail. */
export async function onMailChanged(handler: (change: MailChanged) => void): Promise<UnlistenFn> {
  // async so a missing Tauri runtime becomes a rejection, not a synchronous throw
  return listen<unknown>("mail://changed", (event) => {
    if (isMailChanged(event.payload)) handler(event.payload);
  });
}

/** Background sync finished a pass over the accounts. */
export async function onSyncStatus(handler: (status: SyncStatus) => void): Promise<UnlistenFn> {
  return listen<unknown>("mail://sync", (event) => {
    if (isSyncStatus(event.payload)) handler(event.payload);
  });
}

/** A notification was clicked. */
export async function onMailOpen(handler: (target: MailOpen) => void): Promise<UnlistenFn> {
  return listen<unknown>("mail://open", (event) => {
    if (isMailOpen(event.payload)) handler(event.payload);
  });
}
