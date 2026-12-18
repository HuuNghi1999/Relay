import { useEffect, useState } from "react";
import { mailThreadsList } from "../ipc/mail";
import type { MailThreadSummary } from "../ipc/mail";

/**
 * What this device kept that matches a Gmail search, asked for alongside it.
 * It is shown only while Gmail has not answered, or when it cannot be reached.
 * Failures are ignored: the preview is a bonus, never an error.
 */
export function useLocalPreview(accountIds: number[], query: string | null): MailThreadSummary[] {
  const accountsKey = accountIds.join();
  const key = query === null ? "" : `${accountsKey}|${query}`;
  const [found, setFound] = useState<{ key: string; rows: MailThreadSummary[] }>({
    key: "",
    rows: [],
  });

  useEffect(() => {
    if (query === null || accountsKey === "") return;
    let live = true;
    const ids = accountsKey.split(",").map(Number);
    void Promise.all(
      ids.map((id) =>
        mailThreadsList(id, { kind: "local", query }, null).then(
          (page) => page.threads,
          () => [] as MailThreadSummary[],
        ),
      ),
    ).then((lists) => {
      if (!live) return;
      const rows = lists.flat().sort((a, b) => b.dateMs - a.dateMs || a.accountId - b.accountId);
      setFound({ key, rows });
    });
    return () => {
      live = false;
    };
  }, [accountsKey, query, key]);

  return found.key === key ? found.rows : [];
}
