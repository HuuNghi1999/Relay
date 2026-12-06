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

const ERROR_CODES: ReadonlySet<string> = new Set<ErrorCode>([
  "auth_required",
  "network_unavailable",
  "gmail_api",
  "sync_cursor_invalid",
  "storage",
  "send_failed",
  "draft_save_failed",
  "attachment_transfer",
  "notification_unavailable",
  "invalid_input",
  "internal",
]);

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
