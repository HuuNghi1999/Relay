# Scope-to-feature matrix

SECURITY.md requires a matrix mapping every requested OAuth scope to the features that need it. Request
nothing that is not listed here. Classifications are from Google's
[Choose Gmail API scopes](https://developers.google.com/workspace/gmail/api/auth/scopes); re-check them before
any public release.

| Scope                                              | Class         | Needed by                                                                                                       | Milestone |
| -------------------------------------------------- | ------------- | --------------------------------------------------------------------------------------------------------------- | --------- |
| `openid`                                           | Non-sensitive | Stable account identity (`sub`)                                                                                 | M2        |
| `https://www.googleapis.com/auth/userinfo.email`   | Non-sensitive | Show which Gmail account is connected                                                                           | M2        |
| `https://www.googleapis.com/auth/userinfo.profile` | Non-sensitive | Display name for the account switcher                                                                           | M2        |
| `https://www.googleapis.com/auth/gmail.modify`     | Restricted    | Read mail and labels; mark read/unread, star, archive, spam, trash, label; create drafts; send (M3, M4, M5, M6) | M2 grant  |

## Why `gmail.modify` and not something narrower

- `gmail.readonly` cannot archive, label, star, or trash, so the mailbox actions in PRODUCT.md would need a
  second scope anyway.
- `gmail.send` + `gmail.labels` cannot read mail.
- `gmail.modify` covers read, label changes, drafts, and sending, so one consent is enough through M4.
  It does **not** allow immediate permanent deletion that bypasses Trash.

The scope is requested at connect time (M2) even though mail features land in later milestones, so users are
not asked to consent again. The consent screen text and the in-app explanation shown before the Google
redirect must say this plainly.

## Consequences (decided)

- Restricted scope: public distribution would need Google verification and an annual security assessment
  (CASA). Not pursued. Relay is for personal use and friends, published "In production" **unverified**, with
  Google's cap of 100 users and the "unverified app" warning. See OPEN_QUESTIONS.md.
- Tokens never leave the device. There is no Relay server.
