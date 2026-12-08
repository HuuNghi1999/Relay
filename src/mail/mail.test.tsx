import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AccountSummary } from "../ipc/accounts";
import type { MailPage, MailThreadSummary } from "../ipc/mail";
import { installMatchMedia } from "../test/matchMedia";

vi.mock("../ipc/accounts", () => ({
  accountsList: vi.fn(),
  onAccountsChanged: vi.fn(() => Promise.resolve(() => undefined)),
}));
vi.mock("../ipc/mail", () => ({
  mailThreadsList: vi.fn(),
  mailThreadGet: vi.fn(),
  mailInfo: vi.fn(),
  mailOpenLink: vi.fn(() => Promise.resolve(null)),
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

import { AccountsProvider } from "../accounts/AccountsProvider";
import { accountColorSlot } from "../accounts/color";
import App from "../App";
import * as accountsIpc from "../ipc/accounts";
import { IpcError } from "../ipc/client";
import * as mailIpc from "../ipc/mail";
import { ThemeProvider } from "../theme/ThemeProvider";
import { fileSize, listDate } from "./format";
import { frameDocument } from "./MessageFrame";

const account = (id: number): AccountSummary => ({
  id,
  email: `user${id}@example.test`,
  displayName: null,
  status: "active",
  includeInAllInboxes: true,
  isDefaultSender: id === 1,
});

const row = (accountId: number, id: string, patch: Partial<MailThreadSummary> = {}) => ({
  accountId,
  id,
  senders: [`Sender ${id}`],
  subject: `Subject ${id}`,
  snippet: "preview",
  dateMs: 1_700_000_000_000,
  unread: false,
  starred: false,
  messageCount: 1,
  ...patch,
});

const page = (patch: Partial<MailPage> = {}): MailPage => ({
  threads: [],
  next: [],
  failures: [],
  ...patch,
});

function renderApp() {
  installMatchMedia(false);
  render(
    <ThemeProvider initial={{ theme: "light" }}>
      <AccountsProvider>
        <App />
      </AccountsProvider>
    </ThemeProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(accountsIpc.accountsList).mockResolvedValue({
    signInAvailable: true,
    accounts: [account(1), account(2)],
  });
  vi.mocked(mailIpc.mailInfo).mockResolvedValue({ inboxUnread: 7, labels: [], failures: [] });
  vi.mocked(mailIpc.mailThreadsList).mockResolvedValue(
    page({ threads: [row(1, "a", { unread: true }), row(2, "b")] }),
  );
});

describe("thread list", () => {
  it("shows which account owns every row in All Inboxes", async () => {
    renderApp();
    const first = await screen.findByRole("button", { name: /Subject a/ });
    expect(first).toHaveTextContent("user1@example.test");
    expect(first).toHaveTextContent("Unread");
    expect(screen.getByRole("button", { name: /Subject b/ })).toHaveTextContent(
      "user2@example.test",
    );
    expect(mailIpc.mailThreadsList).toHaveBeenCalledWith(null, { kind: "inbox" }, null);
    await waitFor(() =>
      expect(screen.getByRole("button", { name: /^Inbox/ })).toHaveTextContent("7"),
    );
  });

  it("marks unread rows and gives each account its own colour next to the address", async () => {
    renderApp();
    const unread = await screen.findByRole("button", { name: /Subject a/ });
    const read = screen.getByRole("button", { name: /Subject b/ });
    expect(unread).toHaveClass("rl-thread--unread");
    expect(read).not.toHaveClass("rl-thread--unread");
    expect(read).not.toHaveTextContent("Unread");
    expect(unread.querySelector(".rl-account-dot")).toHaveClass("rl-account-dot--1");
    expect(read.querySelector(".rl-account-dot")).toHaveClass("rl-account-dot--2");
    expect(within(read).getByTitle("user2@example.test")).toHaveTextContent("user2@example.test");
  });

  it("keeps the account colour in the switcher and the reader", async () => {
    vi.mocked(mailIpc.mailThreadGet).mockResolvedValue({
      accountId: 2,
      id: "b",
      subject: "Subject b",
      messages: [],
    });
    renderApp();
    await userEvent.click(await screen.findByRole("button", { name: /Subject b/ }));
    const label = await within(screen.getByRole("article")).findByText("user2@example.test");
    expect(label.querySelector(".rl-account-dot")).toHaveClass("rl-account-dot--2");
    await userEvent.click(
      screen.getByRole("button", { name: "Switch Gmail account: All Inboxes" }),
    );
    const option = screen.getByRole("menuitemradio", { name: "user2@example.test" });
    expect(option.querySelector(".rl-account-dot")).toHaveClass("rl-account-dot--2");
  });

  it("reloads for the chosen mailbox and on refresh", async () => {
    renderApp();
    await screen.findByRole("button", { name: /Subject a/ });
    await userEvent.click(screen.getByRole("button", { name: "Spam" }));
    await waitFor(() =>
      expect(mailIpc.mailThreadsList).toHaveBeenLastCalledWith(null, { kind: "spam" }, null),
    );
    const calls = vi.mocked(mailIpc.mailThreadsList).mock.calls.length;
    await userEvent.click(await screen.findByRole("button", { name: "Refresh" }));
    await waitFor(() =>
      expect(vi.mocked(mailIpc.mailThreadsList).mock.calls.length).toBe(calls + 1),
    );
  });

  it("keeps showing one account's mail when another fails", async () => {
    vi.mocked(mailIpc.mailThreadsList).mockResolvedValue(
      page({ threads: [row(1, "a")], failures: [{ accountId: 2, code: "gmail_api" }] }),
    );
    renderApp();
    expect(await screen.findByRole("button", { name: /Subject a/ })).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("user2@example.test");
  });

  it("distinguishes being offline and offers a retry", async () => {
    vi.mocked(mailIpc.mailThreadsList).mockRejectedValueOnce(
      new IpcError("network_unavailable", "Could not reach Google."),
    );
    renderApp();
    expect(await screen.findByText("You are offline")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByRole("button", { name: /Subject a/ })).toBeInTheDocument();
  });

  it("appends the next page using the cursors", async () => {
    const next = [{ accountId: 1, pageToken: "p2" }];
    vi.mocked(mailIpc.mailThreadsList)
      .mockResolvedValueOnce(page({ threads: [row(1, "a")], next }))
      .mockResolvedValueOnce(page({ threads: [row(1, "older", { dateMs: 1 })] }));
    renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Load more" }));
    expect(await screen.findByRole("button", { name: /Subject older/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Subject a/ })).toBeInTheDocument();
    expect(mailIpc.mailThreadsList).toHaveBeenLastCalledWith(null, { kind: "inbox" }, next);
    expect(screen.queryByRole("button", { name: "Load more" })).not.toBeInTheDocument();
  });

  it("shows labels only for a single account", async () => {
    vi.mocked(mailIpc.mailInfo).mockImplementation((id) =>
      Promise.resolve({
        inboxUnread: 0,
        labels: id === 2 ? [{ accountId: 2, id: "L9", name: "Receipts" }] : [],
        failures: [],
      }),
    );
    renderApp();
    await screen.findByText("Choose one account to see its labels");
    await userEvent.click(
      screen.getByRole("button", { name: "Switch Gmail account: All Inboxes" }),
    );
    await userEvent.click(screen.getByRole("menuitemradio", { name: "user2@example.test" }));
    await userEvent.click(await screen.findByRole("button", { name: "Receipts" }));
    await waitFor(() =>
      expect(mailIpc.mailThreadsList).toHaveBeenLastCalledWith(
        2,
        { kind: "label", id: "L9" },
        null,
      ),
    );
  });
});

describe("reading", () => {
  beforeEach(() => {
    vi.mocked(mailIpc.mailThreadGet).mockResolvedValue({
      accountId: 1,
      id: "a",
      subject: "Subject a",
      messages: [
        {
          id: "m1",
          from: { name: "Your Bank", email: "attacker@evil.test" },
          to: [{ name: "", email: "user1@example.test" }],
          cc: [],
          dateMs: 1_700_000_000_000,
          unread: false,
          spam: false,
          html: "<p>hello</p>",
          blockedRemoteImages: 2,
          attachments: [{ filename: "bill.pdf", mimeType: "application/pdf", size: 2048 }],
        },
      ],
    });
  });

  async function open() {
    renderApp();
    await userEvent.click(await screen.findByRole("button", { name: /Subject a/ }));
    return screen.findByRole("region", { name: "Message from Your Bank" });
  }

  it("always shows the real sender address and the owning account", async () => {
    const message = await open();
    expect(message).toHaveTextContent("<attacker@evil.test>");
    expect(screen.getByRole("article")).toHaveTextContent("user1@example.test");
    expect(message).toHaveTextContent("bill.pdf · 2 KB");
  });

  it("renders the body in a frame that cannot run scripts", async () => {
    const message = await open();
    const frame = within(message).getByTitle("Content of the message from Your Bank");
    expect(frame).toHaveAttribute("sandbox", "allow-same-origin");
    expect(frame.getAttribute("sandbox")).not.toContain("allow-scripts");
    expect(frame.getAttribute("srcdoc")).toContain('img-src data:"');
  });

  it("loads remote images only after the user asks", async () => {
    await open();
    expect(mailIpc.mailThreadGet).toHaveBeenLastCalledWith(1, "a", [], true);
    await userEvent.click(screen.getByRole("button", { name: "Load images" }));
    await waitFor(() =>
      expect(mailIpc.mailThreadGet).toHaveBeenLastCalledWith(1, "a", ["m1"], false),
    );
  });

  it("returns to the list", async () => {
    await open();
    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(await screen.findByRole("button", { name: /Subject b/ })).toBeInTheDocument();
  });
});

describe("spam", () => {
  beforeEach(() => {
    vi.mocked(mailIpc.mailThreadGet).mockResolvedValue({
      accountId: 1,
      id: "a",
      subject: "Subject a",
      messages: [
        {
          id: "m1",
          from: { name: "Prize Team", email: "win@evil.test" },
          to: [],
          cc: [],
          dateMs: 1_700_000_000_000,
          unread: false,
          spam: true,
          html: "<p>claim</p>",
          blockedRemoteImages: 3,
          attachments: [],
        },
      ],
    });
  });

  it("explains the Spam mailbox and shows no unread count for it", async () => {
    renderApp();
    await screen.findByRole("button", { name: /Subject a/ });
    expect(screen.queryByText(/Gmail marked these messages as spam/)).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Spam" }));
    expect(await screen.findByText(/Gmail marked these messages as spam/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Spam" })).toHaveTextContent(/^Spam$/);
  });

  it("warns on a spam message and offers no way to load its images", async () => {
    renderApp();
    await userEvent.click(await screen.findByRole("button", { name: /Subject a/ }));
    const message = await screen.findByRole("region", { name: "Message from Prize Team" });
    expect(message).toHaveTextContent("This message is in Spam");
    expect(screen.queryByRole("button", { name: "Load images" })).not.toBeInTheDocument();
    const frame = within(message).getByTitle("Content of the message from Prize Team");
    expect(frame.getAttribute("srcdoc")).toContain('img-src data:"');
  });
});

describe("helpers", () => {
  it("assigns a stable colour slot that wraps after the last colour", () => {
    expect([1, 2, 3, 4, 5, 6].map(accountColorSlot)).toEqual([1, 2, 3, 4, 5, 6]);
    expect(accountColorSlot(7)).toBe(1);
    expect(accountColorSlot(14)).toBe(2);
  });

  it("builds a locked-down frame document", () => {
    const blocked = frameDocument("<p>x</p>", false);
    expect(blocked).toContain("default-src 'none'");
    expect(blocked).toContain('img-src data:"');
    expect(blocked).not.toContain("https:");
    expect(frameDocument("", true)).toContain("img-src data: https:");
  });

  it("formats dates and sizes", () => {
    const now = new Date(2026, 11, 8, 15, 0);
    expect(listDate(new Date(2026, 11, 8, 9, 5).getTime(), now)).toBe("9:05 AM");
    expect(listDate(new Date(2026, 11, 3).getTime(), now)).toBe("Dec 3");
    expect(listDate(new Date(2025, 0, 2).getTime(), now)).toBe("Jan 2, 2025");
    expect(fileSize(900)).toBe("900 B");
    expect(fileSize(1.5 * 1024 * 1024)).toBe("1.5 MB");
  });
});
