import { useCallback, useEffect, useRef, useState } from "react";
import { strings } from "../i18n/strings";
import { IpcError } from "../ipc/client";
import { mailThreadsList } from "../ipc/mail";
import type { MailboxRef, MailPage, MailThreadSummary } from "../ipc/mail";

export type ThreadsState =
  | { status: "loading" }
  | { status: "failed"; message: string; offline: boolean }
  | { status: "ready"; page: MailPage; loadingMore: boolean; moreError: string | null };

const rowKey = (t: MailThreadSummary) => `${t.accountId}:${t.id}`;

function merge(current: MailPage, next: MailPage): MailPage {
  const seen = new Set(current.threads.map(rowKey));
  const threads = [...current.threads, ...next.threads.filter((t) => !seen.has(rowKey(t)))].sort(
    (a, b) => b.dateMs - a.dateMs,
  );
  return { threads, next: next.next, failures: [...current.failures, ...next.failures] };
}

function describe(e: unknown): { message: string; offline: boolean } {
  if (e instanceof IpcError) {
    return { message: e.message, offline: e.code === "network_unavailable" };
  }
  return { message: strings.mail.loadFailed, offline: false };
}

/**
 * Thread list for one mailbox. The component using it is keyed by account and
 * mailbox, so switching either starts fresh. Late responses are ignored.
 */
export function useThreads(accountId: number | null, mailbox: MailboxRef) {
  const [state, setState] = useState<ThreadsState>({ status: "loading" });
  const [version, setVersion] = useState(0);
  const request = useRef(0);
  // Serialized so an equal mailbox object on re-render does not refetch.
  const mailboxKey = JSON.stringify(mailbox);

  useEffect(() => {
    const id = ++request.current;
    mailThreadsList(accountId, JSON.parse(mailboxKey) as MailboxRef, null)
      .then((page) => {
        if (id === request.current) {
          setState({ status: "ready", page, loadingMore: false, moreError: null });
        }
      })
      .catch((e: unknown) => {
        if (id === request.current) setState({ status: "failed", ...describe(e) });
      });
    return () => {
      request.current += 1;
    };
  }, [accountId, mailboxKey, version]);

  const refresh = useCallback(() => {
    setState({ status: "loading" });
    setVersion((v) => v + 1);
  }, []);

  const loadMore = useCallback(async () => {
    if (state.status !== "ready" || state.loadingMore || state.page.next.length === 0) return;
    const id = request.current;
    setState({ ...state, loadingMore: true, moreError: null });
    try {
      const next = await mailThreadsList(
        accountId,
        JSON.parse(mailboxKey) as MailboxRef,
        state.page.next,
      );
      if (id === request.current) {
        setState({
          status: "ready",
          page: merge(state.page, next),
          loadingMore: false,
          moreError: null,
        });
      }
    } catch (e) {
      if (id === request.current) {
        setState({ ...state, loadingMore: false, moreError: describe(e).message });
      }
    }
  }, [accountId, mailboxKey, state]);

  return { state, refresh, loadMore };
}
