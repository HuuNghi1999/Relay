import { useCallback, useEffect, useRef, useState } from "react";
import { mailDraftSave } from "../ipc/mail";
import { outgoing } from "./draft";
import type { Draft } from "./draft";

/** How long typing has to pause before the draft is saved. */
export const SAVE_AFTER_MS = 2000;
/** How soon a draft Gmail does not have is tried again. */
export const RETRY_AFTER_MS = 30_000;

export type SaveStatus = "idle" | "saving" | "gmail" | "local" | "failed";

/**
 * Saves the message being written as it changes. Rust runs saves, sends and
 * discards of one draft in order, and keeps the encrypted copy when Gmail
 * cannot be reached.
 */
export function useDraftSaving(draft: Draft | null) {
  const [state, setState] = useState<{ key: string; status: SaveStatus } | null>(null);
  const latest = useRef(draft);
  useEffect(() => {
    latest.current = draft;
  });

  const save = useCallback(async (value: Draft): Promise<SaveStatus> => {
    const key = value.draftKey;
    setState({ key, status: "saving" });
    const status = await mailDraftSave(value.accountId, outgoing(value)).catch(
      () => "failed" as const,
    );
    setState({ key, status });
    return status;
  }, []);

  // Nothing is saved until the user changes something.
  const content = draft?.edited
    ? JSON.stringify([draft.accountId, outgoing(draft), draft.files.map((f) => f.id)])
    : null;
  useEffect(() => {
    if (content === null) return;
    const timer = window.setTimeout(() => {
      if (latest.current) void save(latest.current);
    }, SAVE_AFTER_MS);
    return () => window.clearTimeout(timer);
  }, [content, save]);

  useEffect(() => {
    if (state?.status !== "local" && state?.status !== "failed") return;
    const timer = window.setTimeout(() => {
      const current = latest.current;
      if (current?.draftKey === state.key) void save(current);
    }, RETRY_AFTER_MS);
    return () => window.clearTimeout(timer);
  }, [state, save]);

  const status: SaveStatus = draft && state?.key === draft.draftKey ? state.status : "idle";
  return { status, save };
}
