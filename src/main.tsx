import React from "react";
import ReactDOM from "react-dom/client";
import { AccountsProvider } from "./accounts/AccountsProvider";
import App from "./App";
import "./design/fonts";
import "./design/tokens.css";
import "./design/base.css";
import "./ui/ui.css";
import { DEFAULT_SETTINGS, settingsGet } from "./ipc/settings";
import type { Settings } from "./ipc/settings";
import { SyncProvider } from "./mail/SyncProvider";
import { lockBrowser } from "./shell/lockBrowser";
import { InboxSettingsProvider } from "./settings/InboxSettingsProvider";
import { ThemeProvider } from "./theme/ThemeProvider";

/**
 * Load persisted settings before the first render so the theme is correct on
 * first paint. If Rust is unreachable (e.g. opened in a plain browser) fall
 * back to defaults rather than showing nothing.
 */
async function start() {
  if (import.meta.env.PROD) lockBrowser(document);
  let settings: Settings = DEFAULT_SETTINGS;
  try {
    settings = await settingsGet();
  } catch {
    // Keep defaults; the failure is not user-actionable at startup.
  }
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <ThemeProvider initial={settings}>
        <InboxSettingsProvider initial={settings}>
          <AccountsProvider>
            <SyncProvider>
              <App />
            </SyncProvider>
          </AccountsProvider>
        </InboxSettingsProvider>
      </ThemeProvider>
    </React.StrictMode>,
  );
}

void start();
