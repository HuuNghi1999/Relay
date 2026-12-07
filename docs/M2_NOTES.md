# M2 notes — multi-account OAuth

## What exists

- **Storage:** `accounts` table (migration 2): never-reused id, unique Google `sub`, one default sender, and a
  random `credential_ref`. Refresh tokens live only in Windows Credential Manager (`Local` persistence);
  access tokens only in memory. All credential access is serialized (see below).
- **OAuth:** system browser, `127.0.0.1` loopback, PKCE S256, `state`, scopes in `docs/SCOPES.md`.
- **Service:** connect, reconnect (same Google identity required), remove (revokes at Google), per-account
  refresh lock, `auth_required` only for the account whose grant ended. All accounts are re-checked at launch
  and on "Check connection".
- **UI:** permission explanation before redirect, waiting/cancel/failure states, Settings → Accounts, account
  switcher, reconnect prompts.

Google client credentials are read at **build time** from `RELAY_GOOGLE_CLIENT_ID` and
`RELAY_GOOGLE_CLIENT_SECRET`. A build without them says sign-in is not configured.

## Acceptance status (ROADMAP.md M2)

| Criterion                                       | Status                  | Evidence / gap                                                                                                                                  |
| ----------------------------------------------- | ----------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| Two or more accounts can be connected           | Verified                | Two real Google accounts connected by the owner; both still present after Quit and relaunch (database, Credential Manager, and window checked). |
| No plaintext tokens in SQLite or frontend       | Verified (automated)    | Test dumps the table and finds no token; the frontend receives summaries only.                                                                  |
| Disconnecting one account leaves the others     | Verified                | Owner removed one real account and connected again. Database shows account 1 untouched, id 2 gone, new id 3, and two credentials.               |
| Expired/revoked consent isolated to one account | Verified (owner report) | Owner revoked access at Google, used Check connection and Reconnect, and reported correct behavior. Not independently observed.                 |

## Not yet exercised by hand

- Unticking the Gmail permission was hit once by the owner; the exact message shown was not recorded.
- Offline removal (revocation failing) and sign-in cancel/timeout are covered by automated tests only.
- Google accepted the desktop client with secret plus PKCE; whether the secret is strictly required was not tested.

## Notes and limitations

- **Windows Credential Manager and concurrency:** parallel access could make a just-written credential read
  back as missing (observed in tests), so access is serialized in-process.
- Testing publishing status: refresh tokens expire after 7 days, so accounts will need reconnecting weekly.
- Design items not built: per-account notification toggle (M6), account colour/badge, sync times and unread
  counts (M3).
- Settings → Accounts is the only place to set the default sender and All Inboxes membership. Neither affects
  anything visible until mail arrives (M3/M4).
