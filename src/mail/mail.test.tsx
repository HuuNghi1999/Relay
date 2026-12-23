import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AccountSummary } from "../ipc/accounts";
import type { MailPage, MailThread, MailThreadSummary } from "../ipc/mail";
import type { Settings } from "../ipc/settings";
import { strings } from "../i18n/strings";
import { installMatchMedia } from "../test/matchMedia";

vi.mock("../ipc/accounts", () => ({
  accountsList: vi.fn(),
  onAccountsChanged: vi.fn(() => Promise.resolve(() => undefined)),
}));
vi.mock("../ipc/mail", () => ({
  mailContacts: vi.fn(() => Promise.resolve([])),
  mailThreadsList: vi.fn(),
  mailThreadGet: vi.fn(),
  mailThreadAct: vi.fn(() => Promise.resolve(null)),
  mailThreadLabels: vi.fn(() => Promise.resolve(null)),
  mailThreadSetCategory: vi.fn(() => Promise.resolve(null)),
  mailComposePrefill: vi.fn(),
  mailSend: vi.fn(),
  mailDraftSave: vi.fn(() => Promise.resolve("gmail")),
  mailDraftDiscard: vi.fn(() => Promise.resolve(null)),
  mailDraftOpen: vi.fn(),
  mailDraftRecover: vi.fn(() => Promise.resolve(null)),
  mailDraftRelease: vi.fn(() => Promise.resolve(null)),
  mailFileAttach: vi.fn(),
  mailFileRemove: vi.fn(),
  mailInfo: vi.fn(),
  mailCategoryCounts: vi.fn(),
  mailOpenLink: vi.fn(() => Promise.resolve(null)),
  mailAttachmentSave: vi.fn(() => Promise.resolve({ cancelled: false, filename: "bill.pdf" })),
  mailAttachmentOpen: vi.fn(() => Promise.resolve(null)),
}));
vi.mock("../ipc/settings", () => ({
  onSettingsChanged: vi.fn(() => Promise.resolve(() => undefined)),
  settingsSetTheme: vi.fn(),
  settingsSetInboxLayout: vi.fn(),
  settingsSetHiddenCategories: vi.fn(),
  settingsSetLoadRemoteImages: vi.fn(),
  settingsSetUndoSend: vi.fn(),
}));
// The handlers the app registered for news from background sync.
const news = vi.hoisted(() => ({
  changed: [] as Array<(c: { accountId: number; newMail: boolean }) => void>,
  open: [] as Array<(t: { accountId: number; threadId: string | null }) => void>,
  status: [] as Array<(s: { checkedAtMs: number; accounts: number; failing: number }) => void>,
}));
vi.mock("../ipc/sync", () => ({
  syncNow: vi.fn(() => Promise.resolve(null)),
  onMailChanged: vi.fn((handler: (typeof news.changed)[number]) => {
    news.changed.push(handler);
    return Promise.resolve(() => undefined);
  }),
  onSyncStatus: vi.fn((handler: (typeof news.status)[number]) => {
    news.status.push(handler);
    return Promise.resolve(() => undefined);
  }),
  onMailOpen: vi.fn((handler: (typeof news.open)[number]) => {
    news.open.push(handler);
    return Promise.resolve(() => undefined);
  }),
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
import * as syncIpc from "../ipc/sync";
import { frameDocument, tidyBlockedImages } from "./MessageFrame";
import { SyncProvider } from "./SyncProvider";

const ONE_LIST = {
  inboxLayout: "single",
  hiddenCategories: [],
  loadRemoteImages: false,
  undoSendSeconds: 0,
  afterSave: "show",
  syncIntervalSeconds: 60,
  notifications: "full",
  closeToTray: true,
  cacheLimitMb: 500,
} satisfies Partial<Settings>;
const TABS = {
  inboxLayout: "categories",
  hiddenCategories: [],
  loadRemoteImages: false,
  undoSendSeconds: 0,
  afterSave: "show",
  syncIntervalSeconds: 60,
  notifications: "full",
  closeToTray: true,
  cacheLimitMb: 500,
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
  labels: ["INBOX"],
  ...patch,
});

const FLAGS = {
  unread: false,
  starred: false,
  inInbox: true,
  spam: false,
  trashed: false,
  labels: ["INBOX"],
};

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

type Inbox = Pick<
  Settings,
  | "inboxLayout"
  | "hiddenCategories"
  | "loadRemoteImages"
  | "undoSendSeconds"
  | "afterSave"
  | "syncIntervalSeconds"
  | "notifications"
  | "closeToTray"
>;

function renderApp(inbox: Inbox = ONE_LIST) {
  installMatchMedia(false);
  render(
    <ThemeProvider initial={{ theme: "light" }}>
      <InboxSettingsProvider initial={inbox}>
        <AccountsProvider>
          <SyncProvider>
            <App />
          </SyncProvider>
        </AccountsProvider>
      </InboxSettingsProvider>
    </ThemeProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  news.changed.length = 0;
  news.open.length = 0;
  news.status.length = 0;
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
    expect(unread.closest("li")).toHaveClass("rl-thread--unread");
    expect(read.closest("li")).not.toHaveClass("rl-thread--unread");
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

  it("keeps the loaded pages when new mail makes the list read again", async () => {
    const next = [{ accountId: 1, pageToken: "p2" }];
    let arrived = false;
    vi.mocked(mailIpc.mailThreadsList).mockImplementation((id, _box, cursors) => {
      if (cursors) {
        return Promise.resolve(page({ threads: [row(1, "older", { dateMs: 1 })] }));
      }
      if (id !== 1) return Promise.resolve(page());
      const threads = [row(1, "a", { dateMs: 50 })];
      if (arrived) threads.unshift(row(1, "fresh", { dateMs: 90 }));
      return Promise.resolve(page({ threads, next }));
    });
    renderApp();
    await userEvent.click(await screen.findByRole("button", { name: "Load more" }));
    await screen.findByRole("button", { name: /Subject older/ });

    arrived = true;
    act(() => news.changed.forEach((handler) => handler({ accountId: 1, newMail: true })));

    expect(await screen.findByRole("button", { name: /Subject fresh/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Subject older/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Subject a/ })).toBeInTheDocument();
    // The last page was already loaded, so there is still nothing more to ask.
    expect(screen.queryByRole("button", { name: "Load more" })).not.toBeInTheDocument();
  });

  it("shows a slow account's next page without asking again", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const next = [
        { accountId: 1, pageToken: "p2" },
        { accountId: 2, pageToken: "q2" },
      ];
      let answer: (p: MailPage) => void = () => undefined;
      vi.mocked(mailIpc.mailThreadsList).mockImplementation((id, _box, cursors) => {
        if (!cursors) {
          const account = id ?? 1;
          return Promise.resolve(
            page({
              threads: [row(account, account === 1 ? "a" : "b")],
              next: next.filter((c) => c.accountId === account),
            }),
          );
        }
        if (id === 1) return Promise.resolve(page({ threads: [row(1, "older1", { dateMs: 2 })] }));
        return new Promise<MailPage>((resolve) => (answer = resolve));
      });
      renderApp();
      await userEvent.click(await screen.findByRole("button", { name: "Load more" }));
      await act(() => vi.advanceTimersByTimeAsync(2000));
      expect(await screen.findByRole("button", { name: /Subject older1/ })).toBeInTheDocument();
      await act(async () => {
        answer(page({ threads: [row(2, "older2", { dateMs: 1 })] }));
        await vi.advanceTimersByTimeAsync(0);
      });
      expect(await screen.findByRole("button", { name: /Subject older2/ })).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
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
          draft: false,
          attachments: [
            {
              filename: "bill.pdf",
              mimeType: "application/pdf",
              size: 2048,
              risky: false,
              openable: true,
            },
            {
              filename: "setup.exe",
              mimeType: "application/octet-stream",
              size: 10,
              risky: true,
              openable: false,
            },
          ],
        },
      ],
    });
  });

  async function open() {
    renderApp();
    await userEvent.click(await screen.findByRole("button", { name: /Subject a/ }));
    return screen.findByRole("region", { name: "Message from Your Bank" });
  }

  it("replies to the newest message from the account that holds it", async () => {
    vi.mocked(mailIpc.mailComposePrefill).mockResolvedValue({
      to: "attacker@evil.test",
      cc: "",
      subject: "Re: Subject a",
      body: "",
      files: [],
    });
    await open();
    await userEvent.click(screen.getByRole("button", { name: "Reply" }));
    expect(mailIpc.mailComposePrefill).toHaveBeenCalledWith(
      1,
      "a",
      "m1",
      "reply",
      expect.any(String),
    );
    expect(await screen.findByRole("dialog", { name: "Reply" })).toHaveTextContent(
      "user1@example.test",
    );
  });

  it("offers to continue a draft instead of answering it", async () => {
    const thread = await mailIpc.mailThreadGet(1, "a", [], true);
    vi.mocked(mailIpc.mailThreadGet).mockResolvedValue({
      ...thread,
      messages: thread.messages.map((m) => ({ ...m, draft: true })),
    });
    vi.mocked(mailIpc.mailDraftOpen).mockResolvedValue({
      to: "",
      cc: "",
      bcc: "",
      subject: "Half written",
      body: "",
      formatted: false,
      files: [],
    });
    await open();
    expect(screen.queryByRole("button", { name: "Reply" })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Edit draft" }));
    expect(mailIpc.mailDraftOpen).toHaveBeenCalledWith(1, "m1", expect.any(String));
    expect(await screen.findByRole("dialog", { name: "Draft" })).toBeInTheDocument();
  });

  it("offers no reply or forward for spam", async () => {
    const thread = await mailIpc.mailThreadGet(1, "a", [], true);
    vi.mocked(mailIpc.mailThreadGet).mockResolvedValue({ ...thread, spam: true });
    await open();
    for (const name of ["Reply", "Reply all", "Forward"]) {
      expect(screen.queryByRole("button", { name })).not.toBeInTheDocument();
    }
  });

  it("always shows the real sender address and the owning account", async () => {
    const message = await open();
    expect(message).toHaveTextContent("<attacker@evil.test>");
    expect(screen.getByRole("article")).toHaveTextContent("user1@example.test");
    expect(message).toHaveTextContent("bill.pdf · 2 KB");
  });

  it("saves an attachment from the message it belongs to", async () => {
    await open();
    await userEvent.click(screen.getByRole("button", { name: "Save bill.pdf" }));
    expect(mailIpc.mailAttachmentSave).toHaveBeenCalledWith(1, "a", "m1", 0, "bill.pdf");
    expect(await screen.findByText("Saved bill.pdf.")).toBeInTheDocument();
  });

  it("asks before saving a file that can run code", async () => {
    await open();
    await userEvent.click(screen.getByRole("button", { name: "Save setup.exe" }));
    expect(mailIpc.mailAttachmentSave).not.toHaveBeenCalled();
    await userEvent.click(
      within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Save" }),
    );
    expect(mailIpc.mailAttachmentSave).toHaveBeenCalledWith(1, "a", "m1", 1, "setup.exe");
  });

  it("opens documents, but offers no Open for programs", async () => {
    await open();
    expect(screen.queryByRole("button", { name: "Open setup.exe" })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Open bill.pdf" }));
    expect(mailIpc.mailAttachmentOpen).toHaveBeenCalledWith(1, "a", "m1", 0, "bill.pdf");
    expect(mailIpc.mailAttachmentSave).not.toHaveBeenCalled();
  });

  it("cannot save attachments of spam", async () => {
    const thread = await mailIpc.mailThreadGet(1, "a", [], true);
    vi.mocked(mailIpc.mailThreadGet).mockResolvedValue({
      ...thread,
      messages: thread.messages.map((m) => ({ ...m, spam: true })),
    });
    await open();
    expect(screen.getByRole("button", { name: "Save bill.pdf" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Open bill.pdf" })).toBeDisabled();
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

  it("returns to the list when the mailbox that is shown is chosen again", async () => {
    await open();
    await userEvent.click(screen.getByRole("button", { name: /^Inbox/, current: "page" }));
    expect(await screen.findByRole("button", { name: /Subject b/ })).toBeInTheDocument();
    expect(
      screen.queryByRole("region", { name: "Message from Your Bank" }),
    ).not.toBeInTheDocument();
  });

  it("keeps the way back and the actions in a bar that stays in view", async () => {
    await open();
    const sticky = screen.getByRole("button", { name: "Back" }).closest(".rl-reader__sticky");
    expect(sticky).not.toBeNull();
    expect(sticky).toContainElement(screen.getByRole("toolbar", { name: "Conversation actions" }));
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
          draft: false,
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
      undoSendSeconds: 10,
      afterSave: "show",
      syncIntervalSeconds: 60,
      notifications: "full",
      closeToTray: true,
      cacheLimitMb: 500,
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
      undoSendSeconds: 10,
      afterSave: "show",
      syncIntervalSeconds: 60,
      notifications: "full",
      closeToTray: true,
      cacheLimitMb: 500,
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

describe("background sync", () => {
  it("counts the tabs again when mail was read elsewhere", async () => {
    renderApp(TABS);
    await screen.findByRole("tab", { name: /Primary/ });
    const before = vi.mocked(mailIpc.mailCategoryCounts).mock.calls.length;
    act(() => news.changed.forEach((handler) => handler({ accountId: 1, newMail: false })));
    await waitFor(() =>
      expect(vi.mocked(mailIpc.mailCategoryCounts).mock.calls.length).toBeGreaterThan(before),
    );
  });

  it("says what background sync is doing in the title bar", async () => {
    renderApp();
    await screen.findByRole("button", { name: /Subject a/ });
    expect(screen.getByText("Checking mail…")).toBeInTheDocument();
    act(() =>
      news.status.forEach((handler) =>
        handler({ checkedAtMs: Date.now(), accounts: 2, failing: 0 }),
      ),
    );
    expect(await screen.findByText(/^Synced [0-9]/)).toBeInTheDocument();
    act(() =>
      news.status.forEach((handler) =>
        handler({ checkedAtMs: Date.now(), accounts: 2, failing: 1 }),
      ),
    );
    expect(await screen.findByText("Sync problem")).toBeInTheDocument();
    expect(screen.queryByText(/^Synced [0-9]/)).not.toBeInTheDocument();
  });

  const listCalls = () =>
    vi.mocked(mailIpc.mailThreadsList).mock.calls.filter(([, m]) => m.kind === "inbox").length;

  it("reads the open list again, quietly, when new mail arrives", async () => {
    renderApp();
    await screen.findByRole("button", { name: /Subject a/ });
    const before = listCalls();
    vi.mocked(mailIpc.mailThreadsList).mockImplementation(
      answers({ 1: [row(1, "a"), row(1, "fresh")], 2: [row(2, "b")] }),
    );
    act(() => news.changed.forEach((handler) => handler({ accountId: 1, newMail: true })));
    expect(await screen.findByRole("button", { name: /Subject fresh/ })).toBeInTheDocument();
    expect(listCalls()).toBeGreaterThan(before);
    // The list stayed on screen the whole time.
    expect(screen.queryByText("Loading mail…")).not.toBeInTheDocument();
  });

  it("leaves the list alone when the change brought no new mail", async () => {
    renderApp();
    await screen.findByRole("button", { name: /Subject a/ });
    const before = listCalls();
    act(() => news.changed.forEach((handler) => handler({ accountId: 1, newMail: false })));
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(listCalls()).toBe(before);
  });

  it("reads the sidebar counts again for any change, new mail or not", async () => {
    renderApp();
    await screen.findByRole("button", { name: /Subject a/ });
    const before = vi.mocked(mailIpc.mailInfo).mock.calls.length;
    act(() => news.changed.forEach((handler) => handler({ accountId: 1, newMail: false })));
    await waitFor(() =>
      expect(vi.mocked(mailIpc.mailInfo).mock.calls.length).toBeGreaterThan(before),
    );
  });

  it("checks for mail when the window is focused or the network returns", async () => {
    renderApp();
    await screen.findByRole("button", { name: /Subject a/ });
    window.dispatchEvent(new Event("focus"));
    window.dispatchEvent(new Event("online"));
    expect(syncIpc.syncNow).toHaveBeenCalledTimes(2);
  });

  it("opens the conversation of a clicked notification in its own account", async () => {
    vi.mocked(mailIpc.mailThreadGet).mockResolvedValue({
      accountId: 2,
      id: "wanted",
      subject: "The wanted one",
      ...FLAGS,
      messages: [],
    });
    renderApp();
    await screen.findByRole("button", { name: /Subject a/ });
    act(() => news.open.forEach((handler) => handler({ accountId: 2, threadId: "wanted" })));
    expect(await screen.findByRole("article")).toBeInTheDocument();
    expect(mailIpc.mailThreadGet).toHaveBeenCalledWith(
      2,
      "wanted",
      expect.anything(),
      expect.anything(),
    );
    expect(await screen.findByRole("heading", { name: "The wanted one" })).toBeInTheDocument();
  });

  it("only shows the Inbox of the account when the notification covered several", async () => {
    renderApp();
    await screen.findByRole("button", { name: /Subject a/ });
    act(() => news.open.forEach((handler) => handler({ accountId: 2, threadId: null })));
    expect(await screen.findByRole("button", { name: /Subject b/ })).toBeInTheDocument();
    expect(screen.queryByRole("article")).not.toBeInTheDocument();
    expect(mailIpc.mailThreadGet).not.toHaveBeenCalled();
  });
});

describe("search", () => {
  const box = () => screen.getByRole("textbox", { name: "Search mail" });

  async function search(text: string) {
    renderApp();
    await screen.findByRole("button", { name: /Subject a/ });
    await userEvent.type(box(), text);
    await userEvent.click(screen.getByRole("button", { name: "Search" }));
  }

  it("asks every account and says where it searched and what for", async () => {
    await search("from:sarah");
    const mailbox = { kind: "search", query: "from:sarah" };
    await waitFor(() => expect(mailIpc.mailThreadsList).toHaveBeenCalledWith(1, mailbox, null));
    expect(mailIpc.mailThreadsList).toHaveBeenCalledWith(2, mailbox, null);
    expect(await screen.findByRole("heading", { name: "Search results" })).toBeInTheDocument();
    expect(screen.getByText("Gmail search in All accounts: from:sarah")).toBeInTheDocument();
    expect(screen.getByText(/Use subject: or from: to narrow it./)).toBeInTheDocument();
    // Every result names its account.
    expect(screen.getByRole("button", { name: /Subject a/ })).toHaveTextContent(
      "user1@example.test",
    );
  });

  it("adds the filters that are switched on to the query", async () => {
    renderApp();
    await screen.findByRole("button", { name: /Subject a/ });
    await userEvent.click(screen.getByRole("button", { name: "Unread" }));
    await userEvent.click(screen.getByRole("button", { name: "Has attachment" }));
    await userEvent.type(box(), "invoice{Enter}");
    await waitFor(() =>
      expect(mailIpc.mailThreadsList).toHaveBeenCalledWith(
        1,
        { kind: "search", query: "invoice is:unread has:attachment" },
        null,
      ),
    );
  });

  it("keeps the typed words when a filter is switched on after searching", async () => {
    await search("invoice");
    await screen.findByRole("heading", { name: "Search results" });
    expect(box()).toHaveValue("invoice");
    await userEvent.click(screen.getByRole("button", { name: "Unread" }));
    await waitFor(() =>
      expect(mailIpc.mailThreadsList).toHaveBeenCalledWith(
        1,
        { kind: "search", query: "invoice is:unread" },
        null,
      ),
    );
    expect(box()).toHaveValue("invoice");
  });

  it("also asks this device for matches and shows them only while Gmail has not answered", async () => {
    const answers: Array<(p: MailPage) => void> = [];
    vi.mocked(mailIpc.mailThreadsList).mockImplementation((_a, m) =>
      m.kind === "local"
        ? Promise.resolve(page({ threads: [row(1, "kept")] }))
        : m.kind === "search"
          ? new Promise<MailPage>((resolve) => {
              answers.push(resolve);
            })
          : Promise.resolve(page({ threads: [row(1, "a")] })),
    );
    await search("invoice");
    expect(await screen.findByText(/Gmail is still searching/)).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: /Subject kept/ }).length).toBeGreaterThan(0);
    expect(mailIpc.mailThreadsList).toHaveBeenCalledWith(
      1,
      { kind: "local", query: "invoice" },
      null,
    );
    for (const answer of answers) answer(page({ threads: [row(1, "fromgmail")] }));
    expect(await screen.findByRole("button", { name: /Subject fromgmail/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Subject kept/ })).not.toBeInTheDocument();
    expect(screen.queryByText(/Gmail is still searching/)).not.toBeInTheDocument();
  });

  it("falls back to mail kept on this device when Gmail cannot be reached", async () => {
    vi.mocked(mailIpc.mailThreadsList).mockImplementation((_a, m) => {
      if (m.kind === "local") return Promise.resolve(page({ threads: [row(1, "kept")] }));
      if (m.kind === "search")
        return Promise.reject(new IpcError("network_unavailable", "Offline"));
      return Promise.resolve(page({ threads: [row(1, "a")] }));
    });
    await search("invoice");
    expect(await screen.findByText(/Gmail could not be reached/)).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: /Subject kept/ }).length).toBeGreaterThan(0);
  });

  it("shows the usual failure when Gmail cannot be reached and nothing was kept", async () => {
    vi.mocked(mailIpc.mailThreadsList).mockImplementation((_a, m) => {
      if (m.kind === "search")
        return Promise.reject(new IpcError("network_unavailable", "Offline"));
      return Promise.resolve(page({ threads: m.kind === "local" ? [] : [row(1, "a")] }));
    });
    await search("invoice");
    expect(await screen.findByText(strings.mail.offline)).toBeInTheDocument();
  });

  it("does not search for nothing", async () => {
    renderApp();
    await screen.findByRole("button", { name: /Subject a/ });
    expect(screen.getByRole("button", { name: "Search" })).toBeDisabled();
    await userEvent.type(box(), "   {Enter}");
    expect(vi.mocked(mailIpc.mailThreadsList).mock.calls.some(([, m]) => m.kind === "search")).toBe(
      false,
    );
  });

  it("only searches the chosen account", async () => {
    renderApp();
    await screen.findByRole("button", { name: /Subject a/ });
    await userEvent.click(screen.getByRole("button", { name: /Switch Gmail account|All Inboxes/ }));
    await userEvent.click(await screen.findByRole("menuitemradio", { name: /user2@example.test/ }));
    await userEvent.type(box(), "x{Enter}");
    expect(await screen.findByText("Gmail search in user2@example.test: x")).toBeInTheDocument();
    const searched = vi
      .mocked(mailIpc.mailThreadsList)
      .mock.calls.filter(([, m]) => m.kind === "search")
      .map(([id]) => id);
    expect(searched).toEqual([2]);
  });

  it("says when nothing matches", async () => {
    vi.mocked(mailIpc.mailThreadsList).mockImplementation((_, m) =>
      Promise.resolve(page({ threads: m.kind === "search" ? [] : [row(1, "a")] })),
    );
    await search("zzz");
    expect(await screen.findByText("No conversations match this search.")).toBeInTheDocument();
  });

  it("shows what failed and keeps the other account's results", async () => {
    vi.mocked(mailIpc.mailThreadsList).mockImplementation((id, m) =>
      m.kind !== "search"
        ? Promise.resolve(page({ threads: [row(1, "a")] }))
        : id === 2
          ? Promise.reject(new IpcError("network_unavailable", "offline"))
          : Promise.resolve(page({ threads: [row(1, "hit")] })),
    );
    await search("anything");
    expect(await screen.findByRole("button", { name: /Subject hit/ })).toBeInTheDocument();
    expect(screen.queryByText("No conversations match this search.")).not.toBeInTheDocument();
  });

  it("clears with the button or Escape and goes back to the mailbox", async () => {
    await search("from:sarah");
    await screen.findByRole("heading", { name: "Search results" });
    await userEvent.click(screen.getByRole("button", { name: "Clear" }));
    expect(await screen.findByRole("heading", { name: "Inbox" })).toBeInTheDocument();
    expect(box()).toHaveValue("");

    await userEvent.type(box(), "again{Enter}");
    await screen.findByRole("heading", { name: "Search results" });
    await userEvent.keyboard("{Escape}");
    expect(await screen.findByRole("heading", { name: "Inbox" })).toBeInTheDocument();
  });

  it("ends the search when another mailbox is chosen", async () => {
    await search("from:sarah");
    await screen.findByRole("heading", { name: "Search results" });
    await userEvent.click(screen.getByRole("button", { name: "Sent" }));
    expect(await screen.findByRole("heading", { name: "Sent" })).toBeInTheDocument();
    expect(box()).toHaveValue("");
  });

  it("jumps to the box with the slash key", async () => {
    renderApp();
    await screen.findByRole("button", { name: /Subject a/ });
    await userEvent.keyboard("/");
    expect(box()).toHaveFocus();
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

describe("selection, stars, labels and keys", () => {
  const find = (name: RegExp) => screen.findByRole("button", { name });
  const rowOf = (el: HTMLElement) => el.closest("li") as HTMLElement;
  const bar = () => screen.getByRole("toolbar", { name: "Selected conversations" });

  async function start() {
    renderApp();
    await find(/Subject a/);
  }

  const select = async (subject: RegExp) =>
    userEvent.click(within(rowOf(await find(subject))).getByRole("checkbox"));

  it("stars from the list in the owning account without opening or marking read", async () => {
    await start();
    const row = rowOf(await find(/Subject a/));
    await userEvent.click(within(row).getByRole("button", { name: "Star" }));

    expect(mailIpc.mailThreadAct).toHaveBeenCalledTimes(1);
    expect(mailIpc.mailThreadAct).toHaveBeenCalledWith(1, "a", "star");
    expect(await within(row).findByRole("button", { name: "Remove star" })).toBeInTheDocument();
    expect(mailIpc.mailThreadGet).not.toHaveBeenCalled();
    expect(row).toHaveClass("rl-thread--unread");
  });

  it("keeps the star as it was when Gmail refuses", async () => {
    vi.mocked(mailIpc.mailThreadAct).mockRejectedValueOnce(
      new IpcError("network_unavailable", "No network."),
    );
    await start();
    const row = rowOf(await find(/Subject a/));
    await userEvent.click(within(row).getByRole("button", { name: "Star" }));

    expect(await screen.findByText("No network.")).toBeInTheDocument();
    expect(within(row).getByRole("button", { name: "Star" })).toBeInTheDocument();
  });

  it("archives every selected conversation in its own account and undoes them all", async () => {
    await start();
    await userEvent.click(screen.getByRole("checkbox", { name: "Select all loaded" }));
    expect(bar()).toHaveTextContent("2 selected");
    await userEvent.click(within(bar()).getByRole("button", { name: "Archive" }));

    expect(await screen.findByText("2 conversations archived.")).toBeInTheDocument();
    expect(mailIpc.mailThreadAct).toHaveBeenCalledWith(1, "a", "archive");
    expect(mailIpc.mailThreadAct).toHaveBeenCalledWith(2, "b", "archive");
    expect(screen.queryByRole("button", { name: /Subject a/ })).not.toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Undo" }));
    expect(await find(/Subject b/)).toBeInTheDocument();
    expect(mailIpc.mailThreadAct).toHaveBeenCalledWith(2, "b", "move_to_inbox");
  });

  it("says how many failed and leaves those selected", async () => {
    vi.mocked(mailIpc.mailThreadAct).mockImplementation((accountId) =>
      accountId === 2
        ? Promise.reject(new IpcError("network_unavailable", "No network."))
        : Promise.resolve(null),
    );
    await start();
    await userEvent.click(screen.getByRole("checkbox", { name: "Select all loaded" }));
    await userEvent.click(within(bar()).getByRole("button", { name: "Move to Trash" }));

    expect(await screen.findByText("1 of 2 could not be changed. No network.")).toBeInTheDocument();
    expect(bar()).toHaveTextContent("1 selected");
    expect(screen.getByRole("button", { name: /Subject b/ })).toBeInTheDocument();
    vi.mocked(mailIpc.mailThreadAct).mockImplementation(() => Promise.resolve(null));
  });

  it("offers labels only for one account, and applies them there", async () => {
    vi.mocked(mailIpc.mailInfo).mockResolvedValue({
      inboxUnread: 0,
      labels: [{ accountId: 1, id: "Label_1", name: "Work" }],
      failures: [],
    });
    await start();
    await userEvent.click(screen.getByRole("checkbox", { name: "Select all loaded" }));
    await userEvent.click(within(bar()).getByRole("button", { name: "Labels" }));
    expect(screen.getByText(/from one account/)).toBeInTheDocument();

    await select(/Subject b/); // leaves only account 1, and closes the menu
    await userEvent.click(within(bar()).getByRole("button", { name: "Labels" }));
    await userEvent.click(await screen.findByRole("checkbox", { name: "Work" }));
    expect(mailIpc.mailThreadLabels).toHaveBeenCalledWith(1, "a", ["Label_1"], []);
    await waitFor(() => expect(screen.getByRole("checkbox", { name: "Work" })).toBeChecked());
  });

  it("moves a conversation to another tab, out of the one shown", async () => {
    renderApp(TABS);
    await select(/Subject a/);
    await userEvent.click(within(bar()).getByRole("button", { name: "Move to tab" }));
    expect(screen.getByRole("button", { name: "Primary" })).toBeDisabled();
    await userEvent.click(screen.getByRole("button", { name: "Updates" }));

    expect(mailIpc.mailThreadSetCategory).toHaveBeenCalledWith(1, "a", "updates");
    expect(await screen.findByText("Moved to Updates.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Subject a/ })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Undo" }));
    expect(await find(/Subject a/)).toBeInTheDocument();
    expect(mailIpc.mailThreadSetCategory).toHaveBeenLastCalledWith(1, "a", "primary");
  });

  it("moves with J and K, selects with X, stars with S and clears with Escape", async () => {
    await start();
    const first = await find(/Subject a/);
    const second = screen.getByRole("button", { name: /Subject b/ });
    await userEvent.keyboard("j");
    expect(first).toHaveFocus();
    await userEvent.keyboard("j");
    expect(second).toHaveFocus();
    await userEvent.keyboard("jk");
    expect(first).toHaveFocus();
    await userEvent.keyboard("x");
    expect(bar()).toHaveTextContent("1 selected");
    await userEvent.keyboard("s");
    expect(mailIpc.mailThreadAct).toHaveBeenCalledWith(1, "a", "star");
    await userEvent.keyboard("{Escape}");
    expect(
      screen.queryByRole("toolbar", { name: "Selected conversations" }),
    ).not.toBeInTheDocument();
  });
});
