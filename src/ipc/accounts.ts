import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { call } from "./client";
import type { AccountsOverview } from "./generated/AccountsOverview";
import type { AccountSummary } from "./generated/AccountSummary";
import type { RemovalResult } from "./generated/RemovalResult";

export type { AccountsOverview, AccountSummary, RemovalResult };

function isAccount(value: unknown): value is AccountSummary {
  if (typeof value !== "object" || value === null) return false;
  const v = value as Record<string, unknown>;
  return (
    typeof v.id === "number" &&
    typeof v.email === "string" &&
    (v.displayName === null || typeof v.displayName === "string") &&
    (v.status === "active" || v.status === "auth_required") &&
    typeof v.includeInAllInboxes === "boolean" &&
    typeof v.isDefaultSender === "boolean"
  );
}

export function isAccountsOverview(value: unknown): value is AccountsOverview {
  if (typeof value !== "object" || value === null) return false;
  const v = value as Record<string, unknown>;
  return (
    typeof v.signInAvailable === "boolean" &&
    Array.isArray(v.accounts) &&
    v.accounts.every(isAccount)
  );
}

export async function accountsList(): Promise<AccountsOverview> {
  const raw = await call<unknown>("accounts_list");
  if (!isAccountsOverview(raw)) throw new Error("Unexpected accounts payload");
  return raw;
}

export const accountsConnect = () => call<AccountSummary>("accounts_connect");
export const accountsReconnect = (accountId: number) =>
  call<AccountSummary>("accounts_reconnect", { accountId });
export const accountsCancelConnect = () => call<null>("accounts_cancel_connect");
export const accountsRemove = (accountId: number) =>
  call<RemovalResult>("accounts_remove", { accountId });
export const accountsSetDefaultSender = (accountId: number) =>
  call<null>("accounts_set_default_sender", { accountId });
export const accountsSetIncludeInAll = (accountId: number, include: boolean) =>
  call<null>("accounts_set_include_in_all_inboxes", { accountId, include });
export const accountsVerify = () => call<null>("accounts_verify");

export async function onAccountsChanged(
  handler: (overview: AccountsOverview) => void,
): Promise<UnlistenFn> {
  return listen<unknown>("accounts://changed", (event) => {
    if (isAccountsOverview(event.payload)) handler(event.payload);
  });
}
