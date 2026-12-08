import { useEffect, useState } from "react";
import { mailCategoryCounts } from "../ipc/mail";
import type { MailCategoryCount } from "../ipc/mail";
import type { InboxCategory } from "../ipc/settings";

/**
 * Unread per tab. Best effort, like the sidebar counts: the list reports
 * failures, so a failed request just shows no numbers.
 */
export function useCategoryCounts(
  accountId: number | null,
  hidden: readonly InboxCategory[],
  enabled: boolean,
  version: number,
): MailCategoryCount[] {
  const [counts, setCounts] = useState<MailCategoryCount[]>([]);
  const hiddenKey = hidden.join();

  useEffect(() => {
    if (!enabled) return;
    let cancelled = false;
    mailCategoryCounts(accountId, hiddenKey ? (hiddenKey.split(",") as InboxCategory[]) : [])
      .then((next) => {
        if (!cancelled) setCounts(next);
      })
      .catch(() => {
        if (!cancelled) setCounts([]);
      });
    return () => {
      cancelled = true;
    };
  }, [accountId, hiddenKey, enabled, version]);

  return counts;
}
