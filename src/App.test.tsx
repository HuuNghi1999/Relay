import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { installMatchMedia } from "./test/matchMedia";

vi.mock("./ipc/mail", () => ({
  mailDraftRecover: vi.fn(() => Promise.resolve(null)),
  mailThreadsList: vi.fn(() => Promise.resolve({ threads: [], next: [], failures: [] })),
  mailInfo: vi.fn(() => Promise.resolve({ inboxUnread: 0, labels: [], failures: [] })),
}));
vi.mock("./ipc/accounts", () => ({
  accountsList: vi.fn(() => Promise.resolve({ signInAvailable: false, accounts: [] })),
  onAccountsChanged: vi.fn(() => Promise.resolve(() => undefined)),
}));
vi.mock("./ipc/settings", () => ({
  onSettingsChanged: vi.fn(() => Promise.resolve(() => undefined)),
  settingsSetTheme: vi.fn(),
}));
vi.mock("./ipc/windowControls", () => ({
  windowControls: {
    minimize: vi.fn(),
    toggleMaximize: vi.fn(),
    close: vi.fn(),
    isMaximized: vi.fn(() => Promise.resolve(false)),
    onResized: vi.fn(() => Promise.resolve(() => undefined)),
  },
}));

import { AccountsProvider } from "./accounts/AccountsProvider";
import App from "./App";
import { InboxSettingsProvider } from "./settings/InboxSettingsProvider";
import { ThemeProvider } from "./theme/ThemeProvider";

function renderApp() {
  installMatchMedia(false);
  render(
    <ThemeProvider initial={{ theme: "system" }}>
      <InboxSettingsProvider
        initial={{
          inboxLayout: "single",
          hiddenCategories: [],
          loadRemoteImages: false,
          undoSendSeconds: 10,
          afterSave: "show",
          syncIntervalSeconds: 60,
          notifications: "full",
          closeToTray: true,
        }}
      >
        <AccountsProvider>
          <App />
        </AccountsProvider>
      </InboxSettingsProvider>
    </ThemeProvider>,
  );
}

describe("App shell", () => {
  it("opens on Inbox with a truthful no-account state and no sample mail", async () => {
    renderApp();
    expect(screen.getByRole("heading", { name: "Inbox", level: 1 })).toBeInTheDocument();
    expect(await screen.findByText("No Gmail account connected")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Compose" })).toBeDisabled();
  });

  it("navigates between mailboxes and marks the current one", async () => {
    renderApp();
    await userEvent.click(screen.getByRole("button", { name: /Starred/ }));
    expect(screen.getByRole("heading", { name: "Starred", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Starred/ })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("button", { name: /Inbox/ })).not.toHaveAttribute("aria-current");
  });

  it("opens Settings and returns to a mailbox", async () => {
    renderApp();
    await userEvent.click(screen.getByRole("button", { name: /Settings/ }));
    expect(screen.getByRole("heading", { name: /Appearance & preferences/ })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: /Trash/ }));
    expect(screen.getByRole("heading", { name: "Trash", level: 1 })).toBeInTheDocument();
  });

  it("collapses and expands the sidebar", async () => {
    renderApp();
    await userEvent.click(screen.getByRole("button", { name: "Collapse sidebar" }));
    expect(screen.getByRole("button", { name: "Expand sidebar" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Compose" })).not.toBeInTheDocument();
  });
});
