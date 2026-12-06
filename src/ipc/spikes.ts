import { invoke } from "@tauri-apps/api/core";

/** Mirrors `SpikeReport` in src-tauri/src/spikes/mod.rs. */
export interface SpikeReport {
  name: string;
  ok: boolean;
  detail: string;
}

export type SpikeCommand = "spike_credential_manager" | "spike_sqlite" | "spike_toast";

export function isSpikeReport(value: unknown): value is SpikeReport {
  if (typeof value !== "object" || value === null) return false;
  const v = value as Record<string, unknown>;
  return typeof v.name === "string" && typeof v.ok === "boolean" && typeof v.detail === "string";
}

/** Runs a spike command and validates the payload shape coming from Rust. */
export async function runSpike(command: SpikeCommand): Promise<SpikeReport> {
  const raw: unknown = await invoke(command);
  if (!isSpikeReport(raw)) {
    throw new Error(`Unexpected payload from ${command}`);
  }
  return raw;
}

export function setCloseToTray(enabled: boolean): Promise<void> {
  return invoke("spike_set_close_to_tray", { enabled });
}
