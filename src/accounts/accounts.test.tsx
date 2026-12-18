import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AccountsOverview, AccountSummary } from "../ipc/accounts";
import { installMatchMedia } from "../test/matchMedia";

vi.mock("../ipc/mail", () => ({
  mailDraftRecover: vi.fn(() => Promise.resolve(null)),
  mailThreadsList: vi.fn(() => Promise.resolve({ threads: [], next: [], failures: [] })),
  mailInfo: vi.fn(() => Promise.resolve({ inboxUnread: 0, labels: [], failures: [] })),
}));
vi.mock("../ipc/accounts", () => ({
  accountsList: vi.fn(),
  accountsConnect: vi.fn(),
  accountsReconnect: vi.fn(),
  accountsCancelConnect: vi.fn(() => Promise.resolve()),
  accountsRemove: vi.fn(),
  accountsSetDefaultSender: vi.fn(() => Promise.resolve()),
  accountsSetIncludeInAll: vi.fn(() => Promise.resolve()),
  accountsVerify: vi.fn(() => Promise.resolve()),
  onAccountsChanged: vi.fn(() => Promise.resolve(() => undefined)),
}));
vi.mock("../ipc/settings", () => ({
  onSettingsChanged: vi.fn(() => Promise.resolve(() => undefined)),
  settingsSetTheme: vi.fn(),
}));
vi.mock("../ipc/windowControls", () => ({
  windowControls: {
    minimize: vi.fn(),
    toggleMaximize: vi.fn(),
    close: vi.fn(),
    isMaximized: vi.fn(() => Promise.resolve(false)),
    onResized: vi.fn(() => Promise.resolve(() => undefined)),
  },
}));

import App from "../App";
import * as ipc from "../ipc/accounts";
import { IpcError } from "../ipc/client";
import { InboxSettingsProvider } from "../settings/InboxSettingsProvider";
import { ThemeProvider } from "../theme/ThemeProvider";
import { AccountsProvider } from "./AccountsProvider";

function account(id: number, patch: Partial<AccountSummary> = {}): AccountSummary {
  return {
    id,
    email: `user${id}@example.test`,
    displayName: `User ${id}`,
    status: "active",
    includeInAllInboxes: true,
    isDefaultSender: id === 1,
    ...patch,
  };
}

function given(accounts: AccountSummary[], signInAvailable = true) {
  const overview: AccountsOverview = { signInAvailable, accounts };
  vi.mocked(ipc.accountsList).mockResolvedValue(overview);
}

function renderApp() {
  installMatchMedia(false);
  render(
    <ThemeProvider initial={{ theme: "light" }}>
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

async function openAccountSettings() {
  await userEvent.click(screen.getByRole("button", { name: "Settings" }));
  await userEvent.click(screen.getByRole("button", { name: "Accounts" }));
}

const row = (email: string) => screen.getByRole("listitem", { name: email });

beforeEach(() => vi.clearAllMocks());

describe("connecting", () => {
  it("explains permissions before opening the browser", async () => {
    given([]);
    renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Connect Gmail account" }));
    const dialog = screen.getByRole("dialog", { name: "Connect a Gmail account" });
    expect(within(dialog).getByText("Read, compose and send Gmail")).toBeInTheDocument();
    expect(ipc.accountsConnect).not.toHaveBeenCalled();
  });

  it("shows a waiting state that can be cancelled", async () => {
    given([]);
    vi.mocked(ipc.accountsConnect).mockReturnValue(new Promise(() => undefined));
    renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Connect Gmail account" }));
    await userEvent.click(screen.getByRole("button", { name: "Continue with Google" }));
    expect(screen.getByText("Finish signing in in your browser.")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(ipc.accountsCancelConnect).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("reports a failure with the safe message and allows a retry", async () => {
    given([]);
    vi.mocked(ipc.accountsConnect).mockRejectedValueOnce(
      new IpcError("access_denied", "Access was not granted at Google."),
    );
    renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Connect Gmail account" }));
    await userEvent.click(screen.getByRole("button", { name: "Continue with Google" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Access was not granted");
    expect(screen.getByRole("button", { name: "Retry" })).toBeEnabled();
  });

  it("is disabled with an explanation when the build has no Google client", async () => {
    given([], false);
    renderApp();
    expect(
      await screen.findByText("Google sign-in is not configured in this build."),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Connect Gmail account" })).toBeDisabled();
  });
});

describe("multiple accounts", () => {
  it("shows how many accounts are connected without opening anything", async () => {
    given([account(1), account(2)]);
    renderApp();
    const switcher = await screen.findByRole("button", {
      name: "Switch Gmail account: All Inboxes",
    });
    expect(switcher).toHaveTextContent("2 accounts");
  });

  it("shows which account is active and can switch", async () => {
    given([account(1), account(2)]);
    renderApp();
    const switcher = await screen.findByRole("button", {
      name: "Switch Gmail account: All Inboxes",
    });
    await userEvent.click(switcher);
    await userEvent.click(screen.getByRole("menuitemradio", { name: "user2@example.test" }));
    expect(
      screen.getByRole("button", { name: "Switch Gmail account: user2@example.test" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("banner")).toHaveTextContent("user2@example.test");
  });

  it("offers reconnect only for the expired account", async () => {
    given([account(1), account(2, { status: "auth_required" })]);
    renderApp();
    await screen.findByText("Reconnect needed");
    await openAccountSettings();
    expect(within(row("user1@example.test")).queryByRole("button", { name: "Reconnect" })).toBe(
      null,
    );
    vi.mocked(ipc.accountsReconnect).mockResolvedValue(account(2));
    await userEvent.click(
      within(row("user2@example.test")).getByRole("button", { name: "Reconnect" }),
    );
    await userEvent.click(screen.getByRole("button", { name: "Continue with Google" }));
    expect(ipc.accountsReconnect).toHaveBeenCalledWith(2);
    expect(ipc.accountsConnect).not.toHaveBeenCalled();
  });

  it("changes the default sender and All Inboxes membership per account", async () => {
    given([account(1), account(2)]);
    renderApp();
    await screen.findByRole("button", { name: "Switch Gmail account: All Inboxes" });
    await openAccountSettings();
    const second = within(row("user2@example.test"));
    await userEvent.click(second.getByRole("button", { name: "Set default" }));
    await userEvent.click(second.getByRole("checkbox"));
    expect(ipc.accountsSetDefaultSender).toHaveBeenCalledWith(2);
    expect(ipc.accountsSetIncludeInAll).toHaveBeenCalledWith(2, false);
  });
});

describe("removing", () => {
  async function startRemoval() {
    given([account(1), account(2)]);
    renderApp();
    await screen.findByRole("button", { name: "Switch Gmail account: All Inboxes" });
    await openAccountSettings();
    await userEvent.click(
      within(row("user2@example.test")).getByRole("button", { name: "Remove" }),
    );
    return screen.getByRole("alertdialog", { name: "Remove account?" });
  }

  it("confirms first and says the Gmail mailbox is not deleted", async () => {
    const dialog = await startRemoval();
    expect(dialog).toHaveTextContent("Your Gmail mailbox is not deleted.");
    await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(ipc.accountsRemove).not.toHaveBeenCalled();
  });

  it("tells the user when Google could not be told to revoke access", async () => {
    vi.mocked(ipc.accountsRemove).mockResolvedValue({ revokedAtGoogle: false });
    const dialog = await startRemoval();
    await userEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(ipc.accountsRemove).toHaveBeenCalledWith(2));
    expect(await screen.findByRole("alert")).toHaveTextContent("myaccount.google.com/permissions");
  });
});
