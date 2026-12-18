import { useCallback, useEffect, useRef, useState } from "react";
import { strings } from "../i18n/strings";
import { IpcError } from "../ipc/client";
import { mailThreadsList } from "../ipc/mail";
import type { MailboxRef, MailPage, MailThreadSummary } from "../ipc/mail";
import { gather } from "./gather";
import type { Arrival } from "./gather";
import { useSyncVersion } from "./SyncProvider";

export interface Waiting {
  accountId: number;
  page: MailPage;
}

interface Ready {
  status: "ready";
  page: MailPage;
  /** Accounts that have not answered yet. */
  pending: number[];
  /** Answered late: held back until the user asks, so rows do not move. */
  late: Waiting[];
  loadingMore: boolean;
  moreError: string | null;
}

export type ThreadsState =
  { status: "loading" } | { status: "failed"; message: string; offline: boolean } | Ready;

const EMPTY: MailPage = { threads: [], next: [], failures: [] };
const rowKey = (t: MailThreadSummary) => `${t.accountId}:${t.id}`;

/** Adds one account's answer to the list, newest first. */
function add(current: MailPage, accountId: number, incoming: MailPage): MailPage {
  const seen = new Set(current.threads.map(rowKey));
  const threads = [
    ...current.threads,
    ...incoming.threads.filter((t) => !seen.has(rowKey(t))),
  ].sort((a, b) => b.dateMs - a.dateMs || a.accountId - b.accountId);
  const failed = incoming.failures.length > 0;
  return {
    threads,
    // A failed account keeps its place, so the same page can be asked again.
    next: failed
      ? current.next
      : [...current.next.filter((c) => c.accountId !== accountId), ...incoming.next],
    failures: [...current.failures.filter((f) => f.accountId !== accountId), ...incoming.failures],
  };
}

/**
 * Lays a freshly read first page over the list. Pages loaded after it stay, with
 * the place to continue from.
 */
function renew(current: MailPage, accountId: number, fresh: MailPage): MailPage {
  // An account that could not answer keeps its rows as they were.
  if (fresh.failures.length > 0) return add(current, accountId, { ...fresh, threads: [] });
  const found = new Set(fresh.threads.map(rowKey));
  const oldest = Math.min(...fresh.threads.map((t) => t.dateMs));
  // Without another page, this one is the whole mailbox.
  const older = (t: MailThreadSummary) =>
    fresh.next.length > 0 && !found.has(rowKey(t)) && t.dateMs < oldest;
  const kept = current.threads.filter((t) => t.accountId !== accountId || older(t));
  const loadedFurther = kept.some((t) => t.accountId === accountId);
  const page = add({ ...current, threads: kept }, accountId, fresh);
  if (!loadedFurther) return page;
  return { ...page, next: current.next };
}

function describe(e: unknown): { message: string; offline: boolean } {
  if (e instanceof IpcError) {
    return { message: e.message, offline: e.code === "network_unavailable" };
  }
  return { message: strings.mail.loadFailed, offline: false };
}

/** A request that failed outright counts against its account only. */
const failed = (accountId: number, error: unknown): MailPage => ({
  ...EMPTY,
  failures: [{ accountId, code: error instanceof IpcError ? error.code : "internal" }],
});

/** Takes in an answer that arrived after the list was already shown. */
function absorb(state: Ready, accountId: number, page: MailPage): Ready {
  const pending = state.pending.filter((id) => id !== accountId);
  // With no rows on screen, or none to add, nothing can move under the pointer.
  const hold = state.page.threads.length > 0 && page.threads.length > 0;
  return hold
    ? { ...state, pending, late: [...state.late, { accountId, page }] }
    : { ...state, pending, page: add(state.page, accountId, page) };
}

/**
 * Thread list for one mailbox across the given accounts, each asked on its own
 * so a slow one never holds the others back. The component using it is keyed by
 * account and mailbox, so switching either starts fresh. Stale answers are
 * ignored.
 */
export function useThreads(accountIds: number[], mailbox: MailboxRef) {
  const [state, setState] = useState<ThreadsState>({ status: "loading" });
  const [version, setVersion] = useState(0);
  const request = useRef(0);
  // Serialized so equal values on re-render do not refetch.
  const mailboxKey = JSON.stringify(mailbox);
  const accountsKey = accountIds.join();
  // Goes up when background sync finds new mail.
  const synced = useSyncVersion();
  const seenSync = useRef(synced);

  const update = useCallback((change: (ready: Ready) => Ready) => {
    setState((s) => (s.status === "ready" ? change(s) : s));
  }, []);

  useEffect(() => {
    const id = ++request.current;
    const live = () => id === request.current;
    const box = JSON.parse(mailboxKey) as MailboxRef;
    const ids = accountsKey ? accountsKey.split(",").map(Number) : [];
    const cancel = gather(
      ids,
      (accountId) => mailThreadsList(accountId, box, null),
      (arrivals, pending) => {
        if (!live()) return;
        const first = arrivals[0];
        if (first && pending.length === 0 && arrivals.every((a) => a.page === null)) {
          setState({ status: "failed", ...describe(first.error) });
          return;
        }
        const page = arrivals.reduce(
          (all, a) => add(all, a.accountId, a.page ?? failed(a.accountId, a.error)),
          EMPTY,
        );
        setState({
          status: "ready",
          page,
          pending,
          late: [],
          loadingMore: false,
          moreError: null,
        });
      },
      (a) => {
        if (live()) update((s) => absorb(s, a.accountId, a.page ?? failed(a.accountId, a.error)));
      },
    );
    return () => {
      request.current += 1;
      cancel();
    };
  }, [accountsKey, mailboxKey, version, update]);

  // New mail: read the first pages again, quietly. Loaded pages and a "load
  // more" in progress stay as they are.
  useEffect(() => {
    if (seenSync.current === synced) return;
    seenSync.current = synced;
    const id = request.current;
    const box = JSON.parse(mailboxKey) as MailboxRef;
    const ids = accountsKey ? accountsKey.split(",").map(Number) : [];
    for (const accountId of ids) {
      mailThreadsList(accountId, box, null)
        .catch((e: unknown) => failed(accountId, e))
        .then((page) => {
          if (id !== request.current) return;
          setState((s) => {
            if (s.status === "loading") return s;
            if (s.status === "failed") {
              // Whatever stopped the list has passed.
              if (page.failures.length > 0) return s;
              return {
                status: "ready",
                page,
                pending: [],
                late: [],
                loadingMore: false,
                moreError: null,
              };
            }
            // An account still on its way will arrive by itself.
            const waiting =
              s.pending.includes(accountId) || s.late.some((l) => l.accountId === accountId);
            return waiting ? s : { ...s, page: renew(s.page, accountId, page) };
          });
        })
        .catch(() => undefined);
    }
  }, [accountsKey, mailboxKey, synced]);

  const refresh = useCallback(() => {
    setState({ status: "loading" });
    setVersion((v) => v + 1);
  }, []);

  /** Asks one account again, leaving the others as they are. */
  const retry = useCallback(
    async (accountId: number) => {
      const id = request.current;
      update((s) => ({
        ...s,
        page: { ...s.page, failures: s.page.failures.filter((f) => f.accountId !== accountId) },
        pending: [...s.pending, accountId],
      }));
      let page: MailPage;
      try {
        page = await mailThreadsList(accountId, JSON.parse(mailboxKey) as MailboxRef, null);
      } catch (e) {
        page = failed(accountId, e);
      }
      // The user asked for it, so it goes straight into the list.
      if (id === request.current) {
        update((s) => ({
          ...s,
          pending: s.pending.filter((p) => p !== accountId),
          page: add(s.page, accountId, page),
        }));
      }
    },
    [mailboxKey, update],
  );

  /** Inserts the rows of an account that answered late. */
  const show = useCallback(
    (accountId: number) => {
      update((s) => {
        const held = s.late.find((l) => l.accountId === accountId);
        if (!held) return s;
        return {
          ...s,
          late: s.late.filter((l) => l !== held),
          page: add(s.page, accountId, held.page),
        };
      });
    },
    [update],
  );

  const loadMore = useCallback(() => {
    if (state.status !== "ready" || state.loadingMore) return;
    // Accounts still being waited for are not asked twice.
    const busy = new Set([...state.pending, ...state.late.map((l) => l.accountId)]);
    const cursors = state.page.next.filter((c) => !busy.has(c.accountId));
    if (cursors.length === 0) return;
    const id = request.current;
    const live = () => id === request.current;
    const box = JSON.parse(mailboxKey) as MailboxRef;
    // The user asked for these rows, so even a slow account's go straight in.
    const take = (s: Ready, a: Arrival): Ready => {
      const pending = s.pending.filter((p) => p !== a.accountId);
      return a.page
        ? { ...s, pending, page: add(s.page, a.accountId, a.page) }
        : { ...s, pending, moreError: describe(a.error).message };
    };
    update((s) => ({
      ...s,
      loadingMore: true,
      moreError: null,
      pending: [...s.pending, ...cursors.map((c) => c.accountId)],
    }));
    gather(
      cursors.map((c) => c.accountId),
      (accountId) =>
        mailThreadsList(
          accountId,
          box,
          cursors.filter((c) => c.accountId === accountId),
        ),
      (arrivals, pending) => {
        if (!live()) return;
        update((s) => {
          const next = arrivals.reduce(take, s);
          return {
            ...next,
            loadingMore: false,
            pending: [...new Set([...next.pending, ...pending])],
          };
        });
      },
      (a) => {
        if (live()) update((s) => take(s, a));
      },
    );
  }, [mailboxKey, state, update]);

  return { state, refresh, retry, show, loadMore };
}
