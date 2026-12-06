# Google Cloud setup for Relay (OAuth, personal use)

You do this part yourself: it needs your Google account and creates credentials in your name. Nobody else
(including the coding agent) should create the project or handle your Google password.

Menu names in the Google Cloud Console change from time to time. If a label differs slightly, follow the
intent. Reference: [Manage App Audience](https://support.google.com/cloud/answer/15549945) and
[OAuth app state overview](https://developers.google.com/identity/protocols/oauth2/production-readiness/overview).

Decisions this guide follows (see OPEN_QUESTIONS.md): scopes `openid`, `userinfo.email`,
`userinfo.profile`, `gmail.modify`; personal use; app published **In production, unverified**.

## 1. Create the project

1. Open <https://console.cloud.google.com/> and sign in.
2. Project picker → **New project** → name it `Relay Desktop` → **Create**. Make sure it is the selected project.

## 2. Enable the Gmail API

1. **APIs & Services → Library**, search **Gmail API**, open it, click **Enable**.

## 3. Configure Google Auth platform (consent screen)

1. Open **Google Auth platform** (or **APIs & Services → OAuth consent screen**) and click **Get started**.
2. **App information:** app name `Relay`, user support email = your email.
3. **Audience:** choose **External**.
4. **Contact information:** your email. Accept the policy and **Create**.

## 4. Add the scopes

1. **Data Access → Add or remove scopes**.
2. Select exactly these (paste into "Manually add scopes" if they are not listed):
   - `openid`
   - `https://www.googleapis.com/auth/userinfo.email`
   - `https://www.googleapis.com/auth/userinfo.profile`
   - `https://www.googleapis.com/auth/gmail.modify`
3. **Update**, then **Save**. Do not add any other scope.

## 5. Publish (avoids the 7-day token expiry)

In **Testing** status, refresh tokens expire after 7 days and only listed test users can sign in. For personal
use, move the app to production:

1. **Audience → Publishing status → Publish app**, and confirm.
2. Google may suggest verification because `gmail.modify` is restricted. **Skip it.** The app stays
   unverified: up to 100 users, and everyone sees an "unverified app" warning at sign-in
   (click **Advanced → Go to Relay (unsafe)**). That warning is expected for your own app.

If you would rather keep **Testing**: add every Gmail address you will connect under **Audience → Test users**,
and expect to reconnect each account weekly.

## 6. Create the OAuth client

1. **Clients → Create client**.
2. **Application type: Desktop app**, name `Relay Desktop`, **Create**.
3. Copy the **Client ID** and **Client secret**.

Google documents this secret as non-confidential for desktop apps (a public client), and Relay uses PKCE too.
Still, **do not paste it into chat, issues, or commits.**

## 7. Give the values to the build (never commit them)

Relay reads them from environment variables at build time. In PowerShell, in the same window you build from:

```powershell
$env:RELAY_GOOGLE_CLIENT_ID = "<your client id>"
$env:RELAY_GOOGLE_CLIENT_SECRET = "<your client secret>"
npm run tauri build
```

(`npm run tauri dev` works the same way.) If either variable is missing, Relay must show a clear
"Google sign-in is not configured" message instead of failing silently. This is implemented in M2.

## 8. Account hygiene while testing

- To test "reconnect", remove Relay's access at <https://myaccount.google.com/permissions> for one account.
- Use a throwaway Gmail account for testing if you want to keep real mail out of development.
