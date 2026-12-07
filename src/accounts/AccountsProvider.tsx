import { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { strings } from "../i18n/strings";
import {
  accountsCancelConnect,
  accountsConnect,
  accountsList,
  accountsReconnect,
  accountsRemove,
  accountsSetDefaultSender,
  accountsSetIncludeInAll,
  accountsVerify,
  onAccountsChanged,
} from "../ipc/accounts";
import type { AccountsOverview, AccountSummary, RemovalResult } from "../ipc/accounts";
import { IpcError } from "../ipc/client";

/** State of the sign-in dialog. `reconnectId` is null when adding an account. */
export type ConnectFlow =
  | { kind: "closed" }
  | { kind: "explain"; reconnectId: number | null }
  | { kind: "waiting"; reconnectId: number | null }
  | { kind: "failed"; reconnectId: number | null; message: string };

type Phase = "loading" | "ready" | "failed";

interface AccountsContextValue {
  phase: Phase;
  signInAvailable: boolean;
  accounts: readonly AccountSummary[];
  reload: () => Promise<void>;
  flow: ConnectFlow;
  openConnect: (reconnectId: number | null) => void;
  startSignIn: () => Promise<void>;
  closeConnect: () => void;
  remove: (id: number) => Promise<RemovalResult>;
  setDefaultSender: (id: number) => Promise<void>;
  setIncludeInAll: (id: number, include: boolean) => Promise<void>;
  verify: () => Promise<void>;
}

const AccountsContext = createContext<AccountsContextValue | null>(null);

const EMPTY: AccountsOverview = { signInAvailable: false, accounts: [] };

export function AccountsProvider({ children }: { children: ReactNode }) {
  const [phase, setPhase] = useState<Phase>("loading");
  const [overview, setOverview] = useState<AccountsOverview>(EMPTY);
  const [flow, setFlow] = useState<ConnectFlow>({ kind: "closed" });

  const apply = useCallback((next: AccountsOverview) => {
    setOverview(next);
    setPhase("ready");
  }, []);

  const reload = useCallback(async () => {
    try {
      apply(await accountsList());
    } catch {
      setPhase("failed");
    }
  }, [apply]);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    onAccountsChanged(apply)
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => undefined); // without events, actions still reload explicitly
    accountsList()
      .then((next) => {
        if (!cancelled) apply(next);
      })
      .catch(() => {
        if (!cancelled) setPhase("failed");
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [apply]);

  const openConnect = useCallback((reconnectId: number | null) => {
    setFlow({ kind: "explain", reconnectId });
  }, []);

  const reconnectId = flow.kind === "closed" ? null : flow.reconnectId;

  const startSignIn = useCallback(async () => {
    setFlow({ kind: "waiting", reconnectId });
    try {
      await (reconnectId === null ? accountsConnect() : accountsReconnect(reconnectId));
      await reload();
      setFlow({ kind: "closed" });
    } catch (e) {
      if (e instanceof IpcError && e.code === "cancelled") {
        setFlow({ kind: "closed" });
        return;
      }
      const message = e instanceof IpcError ? e.message : strings.connect.genericError;
      setFlow({ kind: "failed", reconnectId, message });
    }
  }, [reconnectId, reload]);

  const closeConnect = useCallback(() => {
    // Closing while Google is open must also stop the waiting flow in Rust.
    if (flow.kind === "waiting") void accountsCancelConnect().catch(() => undefined);
    setFlow({ kind: "closed" });
  }, [flow.kind]);

  const remove = useCallback(
    async (id: number) => {
      const result = await accountsRemove(id);
      await reload();
      return result;
    },
    [reload],
  );

  const setDefaultSender = useCallback(
    async (id: number) => {
      await accountsSetDefaultSender(id);
      await reload();
    },
    [reload],
  );

  const setIncludeInAll = useCallback(
    async (id: number, include: boolean) => {
      await accountsSetIncludeInAll(id, include);
      await reload();
    },
    [reload],
  );

  const verify = useCallback(async () => {
    await accountsVerify();
    await reload();
  }, [reload]);

  const value = useMemo(
    () => ({
      phase,
      signInAvailable: overview.signInAvailable,
      accounts: overview.accounts,
      reload,
      flow,
      openConnect,
      startSignIn,
      closeConnect,
      remove,
      setDefaultSender,
      setIncludeInAll,
      verify,
    }),
    [
      phase,
      overview,
      reload,
      flow,
      openConnect,
      startSignIn,
      closeConnect,
      remove,
      setDefaultSender,
      setIncludeInAll,
      verify,
    ],
  );
  return <AccountsContext.Provider value={value}>{children}</AccountsContext.Provider>;
}

export function useAccounts(): AccountsContextValue {
  const ctx = useContext(AccountsContext);
  if (!ctx) throw new Error("useAccounts must be used inside AccountsProvider");
  return ctx;
}
