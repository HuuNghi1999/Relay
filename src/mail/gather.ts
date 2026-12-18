import type { MailPage } from "../ipc/mail";

/** How long the first rows wait for slower accounts. */
export const GRACE_MS = 2000;

/** One account's answer: a page, or the error the request failed with. */
export type Arrival =
  | { accountId: number; page: MailPage; error: null }
  | { accountId: number; page: null; error: unknown };

/**
 * Asks every account separately. Answers that arrive together are handed over
 * as one batch, so a normal load does not shift rows around. After the grace
 * period the batch goes out with whatever succeeded, and each slower account
 * follows on its own.
 */
export function gather(
  accountIds: readonly number[],
  fetch: (accountId: number) => Promise<MailPage>,
  onBatch: (arrivals: Arrival[], pending: number[]) => void,
  onLate: (arrival: Arrival) => void,
): () => void {
  const early: Arrival[] = [];
  const waiting = new Set(accountIds);
  let delivered = false;
  let overdue = false;

  function deliver() {
    if (delivered) return;
    const usable = overdue && early.some((a) => a.page !== null);
    if (waiting.size > 0 && !usable) return;
    delivered = true;
    clearTimeout(timer);
    onBatch([...early], [...waiting]);
  }

  const timer = setTimeout(() => {
    overdue = true;
    deliver();
  }, GRACE_MS);

  for (const accountId of accountIds) {
    void fetch(accountId)
      .then(
        (page): Arrival => ({ accountId, page, error: null }),
        (error: unknown): Arrival => ({ accountId, page: null, error }),
      )
      .then((arrival) => {
        waiting.delete(accountId);
        if (delivered) return onLate(arrival);
        early.push(arrival);
        deliver();
      });
  }
  // With no account to ask there is nothing to wait for.
  if (accountIds.length === 0) queueMicrotask(deliver);

  return () => clearTimeout(timer);
}
