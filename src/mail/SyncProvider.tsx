import { createContext, useContext, useEffect, useState } from "react";
import type { ReactNode } from "react";
import { onMailChanged, onSyncStatus, syncNow } from "../ipc/sync";
import type { SyncStatus } from "../ipc/sync";

/** How many times sync found new mail (lists read again) or any change. */
const Versions = createContext({ newMail: 0, any: 0 });
/** The last pass of background sync, or null before the first one ends. */
const Status = createContext<SyncStatus | null>(null);

export function SyncProvider({ children }: { children: ReactNode }) {
  const [versions, setVersions] = useState({ newMail: 0, any: 0 });
  const [status, setStatus] = useState<SyncStatus | null>(null);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    onMailChanged((change) => {
      setVersions((v) => ({
        newMail: v.newMail + (change.newMail ? 1 : 0),
        any: v.any + 1,
      }));
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => undefined); // no sync news without the Tauri runtime
    let cancelledStatus = false;
    let unlistenStatus: (() => void) | undefined;
    onSyncStatus(setStatus)
      .then((fn) => {
        if (cancelledStatus) fn();
        else unlistenStatus = fn;
      })
      .catch(() => undefined);
    // Coming back to the window or to the network: check without waiting.
    const check = () => void syncNow().catch(() => undefined);
    window.addEventListener("focus", check);
    window.addEventListener("online", check);
    return () => {
      cancelled = true;
      cancelledStatus = true;
      unlisten?.();
      unlistenStatus?.();
      window.removeEventListener("focus", check);
      window.removeEventListener("online", check);
    };
  }, []);

  return (
    <Versions.Provider value={versions}>
      <Status.Provider value={status}>{children}</Status.Provider>
    </Versions.Provider>
  );
}

/** Changes each time background sync finds new mail. */
export function useSyncVersion(): number {
  return useContext(Versions).newMail;
}

/** How the last background check went. */
export function useSyncStatus(): SyncStatus | null {
  return useContext(Status);
}

/** Changes each time background sync finds any change, such as a read mark. */
export function useSyncActivity(): number {
  return useContext(Versions).any;
}
