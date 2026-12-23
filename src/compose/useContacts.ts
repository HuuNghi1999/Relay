import { useEffect, useState } from "react";
import { mailContacts } from "../ipc/mail";
import type { MailContact } from "../ipc/mail";

const NONE: readonly MailContact[] = [];

/** The sending account's contacts. Empty until they have been read. */
export function useContacts(accountId: number): readonly MailContact[] {
  const [loaded, setLoaded] = useState({ accountId, contacts: NONE });

  useEffect(() => {
    let cancelled = false;
    mailContacts(accountId)
      .then((contacts) => {
        if (!cancelled) setLoaded({ accountId, contacts });
      })
      // Suggestions are optional: without them addresses are typed in full.
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [accountId]);

  // Never offer one account's people while writing from another.
  return loaded.accountId === accountId ? loaded.contacts : NONE;
}
