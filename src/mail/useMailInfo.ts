import { useEffect, useState } from "react";
import { mailInfo } from "../ipc/mail";
import type { MailInfo } from "../ipc/mail";

const NOTHING: MailInfo = { inboxUnread: 0, labels: [], failures: [] };

/**
 * Unread count and labels for the sidebar. Best effort: the mail list reports
 * failures, so here a failed request just shows no counts.
 */
export function useMailInfo(
  accountId: number | null,
  enabled: boolean,
  version: string,
  /** Reloads without clearing what is shown. */
  tick: number,
) {
  const key = `${accountId ?? "all"}:${version}`;
  const [loaded, setLoaded] = useState<{ key: string; info: MailInfo } | null>(null);

  useEffect(() => {
    if (!enabled) return;
    let cancelled = false;
    mailInfo(accountId)
      .then((info) => {
        if (!cancelled) setLoaded({ key, info });
      })
      .catch(() => {
        if (!cancelled) setLoaded({ key, info: NOTHING });
      });
    return () => {
      cancelled = true;
    };
  }, [accountId, enabled, key, tick]);

  // Never show one account's counts or labels under another.
  return enabled && loaded?.key === key ? loaded.info : NOTHING;
}
