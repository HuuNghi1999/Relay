import { invoke } from "@tauri-apps/api/core";
import type { AppErrorPayload } from "./generated/AppErrorPayload";
import type { ErrorCode } from "./generated/ErrorCode";

/** Error thrown by every IPC call. Carries only the safe code + message from Rust. */
export class IpcError extends Error {
  readonly code: ErrorCode;

  constructor(code: ErrorCode, message: string) {
    super(message);
    this.name = "IpcError";
    this.code = code;
  }
}

// A Record so the compiler fails when Rust adds a code that is missing here.
const KNOWN_CODES: Record<ErrorCode, true> = {
  auth_required: true,
  network_unavailable: true,
  gmail_api: true,
  rate_limited: true,
  sync_cursor_invalid: true,
  storage: true,
  send_failed: true,
  draft_save_failed: true,
  attachment_transfer: true,
  notification_unavailable: true,
  invalid_input: true,
  internal: true,
  cancelled: true,
  connect_in_progress: true,
  sign_in_not_configured: true,
  sign_in_timeout: true,
  access_denied: true,
  missing_scope: true,
  wrong_account: true,
};
const ERROR_CODES: ReadonlySet<string> = new Set(Object.keys(KNOWN_CODES));

export function isAppErrorPayload(value: unknown): value is AppErrorPayload {
  if (typeof value !== "object" || value === null) return false;
  const v = value as Record<string, unknown>;
  return typeof v.code === "string" && ERROR_CODES.has(v.code) && typeof v.message === "string";
}

/** Normalizes anything thrown by `invoke` into an IpcError without leaking detail. */
export function toIpcError(e: unknown): IpcError {
  if (isAppErrorPayload(e)) return new IpcError(e.code, e.message);
  return new IpcError("internal", "Something went wrong.");
}

/** The single place React code reaches Rust. Feature modules wrap it with typed functions. */
export async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (e) {
    throw toIpcError(e);
  }
}
