import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AccountSummary } from "../ipc/accounts";
import type { MailPage, MailThread, MailThreadSummary } from "../ipc/mail";
import type { Settings } from "../ipc/settings";
import { installMatchMedia } from "../test/matchMedia";

vi.mock("../ipc/accounts", () => ({
  accountsList: vi.fn(),
  onAccountsChanged: vi.fn(() => Promise.resolve(() => undefined)),
}));
vi.mock("../ipc/mail", () => ({
  mailThreadsList: vi.fn(),
  mailThreadGet: vi.fn(),
  mailThreadAct: vi.fn(() => Promise.resolve(null)),
  mailInfo: vi.fn(),
  mailCategoryCounts: vi.fn(),
  mailOpenLink: vi.fn(() => Promise.resolve(null)),
}));
vi.mock("../ipc/settings", () => ({
  onSettingsChanged: vi.fn(() => Promise.resolve(() => undefined)),
  settingsSetTheme: vi.fn(),
  settingsSetInboxLayout: vi.fn(),
  settingsSetHiddenCategories: vi.fn(),
  settingsSetLoadRemoteImages: vi.fn(),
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
import * as settingsIpc from "../ipc/settings";
import { InboxSettingsProvider } from "../settings/InboxSettingsProvider";
import { ThemeProvider } from "../theme/ThemeProvider";
import { fileSize, listDate } from "./format";
import { frameDocument, tidyBlockedImages } from "./MessageFrame";

const ONE_LIST = {
  inboxLayout: "single",
  hiddenCategories: [],
  loadRemoteImages: false,
} satisfies Partial<Settings>;
const TABS = {
  inboxLayout: "categories",
  hiddenCategories: [],
  loadRemoteImages: false,
} satisfies Partial<Settings>;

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

const FLAGS = { unread: false, starred: false, inInbox: true, spam: false, trashed: false };

const page = (patch: Partial<MailPage> = {}): MailPage => ({
  threads: [],
  next: [],
  failures: [],
  ...patch,
});

/** Each account is asked on its own and answers with its own rows. */
const answers =
  (rows: Record<number, MailThreadSummary[]>) =>
  (accountId: number | null): Promise<MailPage> =>
    Promise.resolve(page({ threads: rows[accountId ?? 0] ?? [] }));

type Inbox = Pick<Settings, "inboxLayout" | "hiddenCategories" | "loadRemoteImages">;

function renderApp(inbox: Inbox = ONE_LIST) {
  installMatchMedia(false);
  render(
    <ThemeProvider initial={{ theme: "light" }}>
      <InboxSettingsProvider initial={inbox}>
        <AccountsProvider>
          <App />
        </AccountsProvider>
      </InboxSettingsProvider>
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
  vi.mocked(mailIpc.mailCategoryCounts).mockResolvedValue([
    { category: "primary", unread: 2, more: false },
    { category: "promotions", unread: 100, more: true },
    { category: "social", unread: 0, more: false },
  ]);
  vi.mocked(mailIpc.mailThreadsList).mockImplementation(
    answers({ 1: [row(1, "a", { unread: true })], 2: [row(2, "b")] }),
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
    expect(mailIpc.mailThreadsList).toHaveBeenCalledWith(1, { kind: "inbox" }, null);
    expect(mailIpc.mailThreadsList).toHaveBeenCalledWith(2, { kind: "inbox" }, null);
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
      ...FLAGS,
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
      expect(mailIpc.mailThreadsList).toHaveBeenLastCalledWith(2, { kind: "spam" }, null),
    );
    const calls = vi.mocked(mailIpc.mailThreadsList).mock.calls.length;
    await userEvent.click(await screen.findByRole("button", { name: "Refresh" }));
    await waitFor(() =>
      expect(vi.mocked(mailIpc.mailThreadsList).mock.calls.length).toBe(calls + 2),
    );
  });

  it("keeps showing one account's mail when another fails", async () => {
    vi.mocked(mailIpc.mailThreadsList).mockImplementation((id) =>
      Promise.resolve(
        id === 1
          ? page({ threads: [row(1, "a")] })
          : page({ failures: [{ accountId: 2, code: "gmail_api" }] }),
      ),
    );
    renderApp();
    expect(await screen.findByRole("button", { name: /Subject a/ })).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("user2@example.test");

    // Retry asks the failed account only.
    vi.mocked(mailIpc.mailThreadsList).mockClear();
    vi.mocked(mailIpc.mailThreadsList).mockImplementation(answers({ 2: [row(2, "b")] }));
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByRole("button", { name: /Subject b/ })).toBeInTheDocument();
    expect(mailIpc.mailThreadsList).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows ready accounts after a moment and inserts a slow one only on request", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      let arrive: (value: MailPage) => void = () => undefined;
      vi.mocked(mailIpc.mailThreadsList).mockImplementation((id) =>
        id === 1
          ? Promise.resolve(page({ threads: [row(1, "a")] }))
          : new Promise((resolve) => {
              arrive = resolve;
            }),
      );
      renderApp();
      await screen.findByRole("heading", { name: "Loading emails" });
      await act(() => vi.advanceTimersByTimeAsync(2000));
      expect(screen.getByRole("button", { name: /Subject a/ })).toBeInTheDocument();
      expect(screen.getByText("Still loading mail for user2@example.test.")).toBeInTheDocument();

      await act(async () => arrive(page({ threads: [row(2, "b")] })));
      expect(screen.getByText("Mail for user2@example.test is ready.")).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: /Subject b/ })).not.toBeInTheDocument();
      await userEvent.click(screen.getByRole("button", { name: "Show mail" }));
      expect(screen.getByRole("button", { name: /Subject b/ })).toBeInTheDocument();
      expect(screen.queryByText(/is ready/)).not.toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("says when Gmail is limiting requests", async () => {
    vi.mocked(mailIpc.mailThreadsList).mockImplementation((id) =>
      Promise.resolve(page(id === 2 ? { failures: [{ accountId: 2, code: "rate_limited" }] } : {})),
    );
    renderApp();
    expect(await screen.findByRole("alert")).toHaveTextContent("Gmail is limiting requests");
  });

  it("explains a list that is slow to load", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      vi.mocked(mailIpc.mailThreadsList).mockReturnValue(new Promise(() => undefined));
      renderApp();
      await screen.findByRole("heading", { name: "Loading emails" });
      expect(screen.queryByText(/taking longer than usual/)).not.toBeInTheDocument();
      await act(() => vi.advanceTimersByTimeAsync(6000));
      expect(screen.getByText(/taking longer than usual/)).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("distinguishes being offline and offers a retry", async () => {
    const offline = new IpcError("network_unavailable", "Could not reach Google.");
    vi.mocked(mailIpc.mailThreadsList).mockRejectedValueOnce(offline);
    vi.mocked(mailIpc.mailThreadsList).mockRejectedValueOnce(offline);
    renderApp();
    expect(await screen.findByText("You are offline")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByRole("button", { name: /Subject a/ })).toBeInTheDocument();
  });

  it("appends the next page using the cursors", async () => {
    const next = [{ accountId: 1, pageToken: "p2" }];
    vi.mocked(mailIpc.mailThreadsList).mockImplementation((id, _box, cursors) => {
      if (cursors) {
        return Promise.resolve(page({ threads: [row(1, "older", { dateMs: 1 })] }));
      }
      return Promise.resolve(id === 1 ? page({ threads: [row(1, "a")], next }) : page());
    });
    renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Load more" }));
    expect(await screen.findByRole("button", { name: /Subject older/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Subject a/ })).toBeInTheDocument();
    expect(mailIpc.mailThreadsList).toHaveBeenLastCalledWith(1, { kind: "inbox" }, next);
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
      ...FLAGS,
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
          imagesAllowed: false,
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

  it("allows images without asking when Rust says so", async () => {
    const thread = await mailIpc.mailThreadGet(1, "a", [], true);
    vi.mocked(mailIpc.mailThreadGet).mockResolvedValue({
      ...thread,
      messages: thread.messages.map((m) => ({ ...m, imagesAllowed: true })),
    });
    const message = await open();
    const frame = within(message).getByTitle("Content of the message from Your Bank");
    expect(frame.getAttribute("srcdoc")).toContain("img-src data: https:");
    expect(screen.queryByRole("button", { name: "Load images" })).not.toBeInTheDocument();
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
      ...FLAGS,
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
          // Even if this were wrong, spam must not load images.
          imagesAllowed: true,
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

describe("inbox categories", () => {
  const category = (name: string, hidden: string[] = []) => ({
    kind: "category",
    category: name,
    hidden,
  });

  it("opens on Primary and shows unread numbers on the tabs", async () => {
    renderApp(TABS);
    await screen.findByRole("button", { name: /Subject a/ });
    expect(mailIpc.mailThreadsList).toHaveBeenCalledWith(2, category("primary"), null);
    expect(screen.getAllByRole("tab")).toHaveLength(5);
    expect(screen.getByRole("tab", { name: /Primary/ })).toHaveAttribute("aria-selected", "true");
    await waitFor(() =>
      expect(screen.getByRole("tab", { name: /Primary/ })).toHaveTextContent("2 unread"),
    );
    expect(screen.getByRole("tab", { name: /Promotions/ })).toHaveTextContent("99+");
    expect(screen.getByRole("tab", { name: "Social" })).toHaveTextContent(/^Social$/);
  });

  it("moves between tabs with the arrow keys and loads each tab once", async () => {
    renderApp(TABS);
    await screen.findByRole("button", { name: /Subject a/ });
    screen.getByRole("tab", { name: /Primary/ }).focus();
    await userEvent.keyboard("{ArrowRight}{Enter}");
    expect(screen.getByRole("tab", { name: /Promotions/ })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    await waitFor(() =>
      expect(mailIpc.mailThreadsList).toHaveBeenLastCalledWith(2, category("promotions"), null),
    );
    const calls = vi.mocked(mailIpc.mailThreadsList).mock.calls.length;
    await userEvent.click(screen.getByRole("tab", { name: /Primary/ }));
    expect(screen.getByRole("button", { name: /Subject a/ })).toBeInTheDocument();
    expect(vi.mocked(mailIpc.mailThreadsList).mock.calls.length).toBe(calls);
  });

  it("leaves hidden tabs out and tells Gmail they belong to Primary", async () => {
    renderApp({ ...TABS, hiddenCategories: ["social", "forums"] });
    await screen.findByRole("button", { name: /Subject a/ });
    expect(screen.getAllByRole("tab")).toHaveLength(3);
    expect(screen.queryByRole("tab", { name: /Social/ })).not.toBeInTheDocument();
    expect(mailIpc.mailThreadsList).toHaveBeenCalledWith(
      2,
      category("primary", ["social", "forums"]),
      null,
    );
  });

  it("switches to one list with the button beside Refresh", async () => {
    vi.mocked(settingsIpc.settingsSetInboxLayout).mockResolvedValue({
      theme: "light",
      ...ONE_LIST,
    });
    renderApp(TABS);
    await userEvent.click(await screen.findByRole("button", { name: "All in one list" }));
    expect(settingsIpc.settingsSetInboxLayout).toHaveBeenCalledWith("single");
    await waitFor(() => expect(screen.queryByRole("tab")).not.toBeInTheDocument());
    expect(mailIpc.mailThreadsList).toHaveBeenLastCalledWith(2, { kind: "inbox" }, null);
  });

  it("has no tabs or layout buttons outside the Inbox", async () => {
    renderApp(TABS);
    await userEvent.click(await screen.findByRole("button", { name: "Spam" }));
    await screen.findByText(/Gmail marked these messages as spam/);
    expect(screen.queryByRole("tab")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "By category" })).not.toBeInTheDocument();
  });

  it("turns on automatic image loading only when asked", async () => {
    vi.mocked(settingsIpc.settingsSetLoadRemoteImages).mockResolvedValue({
      theme: "light",
      inboxLayout: "categories",
      hiddenCategories: [],
      loadRemoteImages: true,
    });
    renderApp(TABS);
    await userEvent.click(screen.getByRole("button", { name: "Settings" }));
    await userEvent.click(screen.getByRole("button", { name: "Inbox", current: false }));
    const images = screen.getByRole("switch", { name: "Load images automatically" });
    expect(images).not.toBeChecked();
    await userEvent.click(images);
    expect(settingsIpc.settingsSetLoadRemoteImages).toHaveBeenCalledWith(true);
    await waitFor(() => expect(images).toBeChecked());
  });

  it("hides a tab from Settings, and says why switches are off in one list", async () => {
    vi.mocked(settingsIpc.settingsSetHiddenCategories).mockResolvedValue({
      theme: "light",
      inboxLayout: "categories",
      hiddenCategories: ["social"],
      loadRemoteImages: false,
    });
    renderApp(TABS);
    await userEvent.click(screen.getByRole("button", { name: "Settings" }));
    await userEvent.click(screen.getByRole("button", { name: "Inbox", current: false }));
    const social = screen.getByRole("switch", { name: "Show Social tab" });
    expect(social).toBeChecked();
    await userEvent.click(social);
    expect(settingsIpc.settingsSetHiddenCategories).toHaveBeenCalledWith(["social"]);
    await waitFor(() => expect(social).not.toBeChecked());
    expect(screen.queryByRole("switch", { name: /Primary/ })).not.toBeInTheDocument();
  });
});

describe("conversation actions", () => {
  const thread = (patch: Partial<MailThread> = {}): MailThread => ({
    accountId: 2,
    id: "b",
    subject: "Subject b",
    messages: [],
    ...FLAGS,
    ...patch,
  });

  async function openB(patch: Partial<MailThread> = {}) {
    vi.mocked(mailIpc.mailThreadGet).mockResolvedValue(thread(patch));
    renderApp();
    await userEvent.click(await screen.findByRole("button", { name: /Subject b/ }));
    return screen.findByRole("toolbar", { name: "Conversation actions" });
  }

  it("marks an unread conversation read when opened, in its own account", async () => {
    await openB({ unread: true });
    expect(mailIpc.mailThreadAct).toHaveBeenCalledWith(2, "b", "mark_read");
    expect(mailIpc.mailThreadAct).toHaveBeenCalledTimes(1);
  });

  it("does not change a conversation that is already read", async () => {
    await openB();
    expect(mailIpc.mailThreadAct).not.toHaveBeenCalled();
  });

  it("archives, removes the row and can undo it", async () => {
    await openB();
    await userEvent.click(
      within(screen.getByRole("toolbar")).getByRole("button", { name: "Archive" }),
    );
    expect(mailIpc.mailThreadAct).toHaveBeenLastCalledWith(2, "b", "archive");
    expect(await screen.findByText("Conversation archived.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Subject b/ })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Subject a/ })).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Undo" }));
    expect(mailIpc.mailThreadAct).toHaveBeenLastCalledWith(2, "b", "move_to_inbox");
    expect(await screen.findByRole("button", { name: /Subject b/ })).toBeInTheDocument();
  });

  it("restores an Inbox conversation to the Inbox when undoing Trash", async () => {
    await openB();
    await userEvent.click(
      within(screen.getByRole("toolbar")).getByRole("button", { name: "Move to Trash" }),
    );
    await userEvent.click(await screen.findByRole("button", { name: "Undo" }));
    expect(vi.mocked(mailIpc.mailThreadAct).mock.calls.map((c) => c[2])).toEqual([
      "trash",
      "untrash",
      "move_to_inbox",
    ]);
  });

  it("keeps the reader open and says so when Gmail refuses", async () => {
    vi.mocked(mailIpc.mailThreadAct).mockRejectedValueOnce(
      new IpcError("network_unavailable", "Could not reach Google."),
    );
    const toolbar = await openB();
    await userEvent.click(
      within(screen.getByRole("toolbar")).getByRole("button", { name: "Archive" }),
    );
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not reach Google.");
    expect(toolbar).toBeInTheDocument();
  });

  it("toggles the star without leaving the conversation", async () => {
    await openB();
    await userEvent.click(
      within(screen.getByRole("toolbar")).getByRole("button", { name: "Star" }),
    );
    expect(mailIpc.mailThreadAct).toHaveBeenLastCalledWith(2, "b", "star");
    expect(await screen.findByRole("button", { name: "Remove star" })).toBeInTheDocument();
  });

  it("offers Not spam, not Archive, on spam", async () => {
    await openB({ spam: true, inInbox: false });
    expect(
      within(screen.getByRole("toolbar")).getByRole("button", { name: "Not spam" }),
    ).toBeInTheDocument();
    expect(
      within(screen.getByRole("toolbar")).queryByRole("button", { name: "Archive" }),
    ).not.toBeInTheDocument();
    expect(
      within(screen.getByRole("toolbar")).queryByRole("button", { name: "Report spam" }),
    ).not.toBeInTheDocument();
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

describe("blocked images", () => {
  it("shows the description as text and never as markup", () => {
    const doc = new DOMParser().parseFromString(
      '<a href="https://a.test/"><img alt="&lt;b&gt;Logo&lt;/b&gt;"></a>' +
        '<img width="1" height="1" alt=""><img src="data:image/png;base64,AAAA" alt="kept">',
      "text/html",
    );
    tidyBlockedImages(doc);

    expect(doc.querySelector("a .rl-image")?.textContent).toBe("<b>Logo</b>");
    expect(doc.querySelector("b")).toBeNull();
    const [spacer, loaded] = [...doc.querySelectorAll("img")];
    expect(spacer?.style.visibility).toBe("hidden");
    expect(loaded?.getAttribute("alt")).toBe("kept");
  });
});
