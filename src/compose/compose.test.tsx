import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AccountSummary } from "../ipc/accounts";
import type { SendResult } from "../ipc/mail";

vi.mock("../ipc/accounts", () => ({
  accountsList: vi.fn(),
  onAccountsChanged: vi.fn(() => Promise.resolve(() => undefined)),
}));
vi.mock("../ipc/mail", () => ({ mailComposePrefill: vi.fn(), mailSend: vi.fn() }));
vi.mock("../ipc/settings", () => ({
  onSettingsChanged: vi.fn(() => Promise.resolve(() => undefined)),
}));

import { AccountsProvider } from "../accounts/AccountsProvider";
import * as accountsIpc from "../ipc/accounts";
import { IpcError } from "../ipc/client";
import * as mailIpc from "../ipc/mail";
import { InboxSettingsProvider } from "../settings/InboxSettingsProvider";
import { ComposeProvider, useCompose } from "./ComposeProvider";

const account = (id: number): AccountSummary => ({
  id,
  email: `user${id}@example.test`,
  displayName: null,
  status: "active",
  includeInAllInboxes: true,
  isDefaultSender: id === 1,
});

function Harness() {
  const { compose, answer, canCompose } = useCompose();
  const original = { accountId: 2, threadId: "t1", messageId: "m1" };
  return (
    <>
      <button disabled={!canCompose} onClick={compose}>
        Compose
      </button>
      <button onClick={() => void answer("reply", original)}>Answer</button>
      <button onClick={() => void answer("forward", original)}>Pass on</button>
      <input aria-label="elsewhere" />
    </>
  );
}

async function start(undoSendSeconds = 0) {
  render(
    <InboxSettingsProvider
      initial={{
        inboxLayout: "single",
        hiddenCategories: [],
        loadRemoteImages: false,
        undoSendSeconds,
      }}
    >
      <AccountsProvider>
        <ComposeProvider defaultAccountId={null}>
          <Harness />
        </ComposeProvider>
      </AccountsProvider>
    </InboxSettingsProvider>,
  );
  await waitFor(() => expect(button("Compose")).toBeEnabled());
}

const button = (name: string) => screen.getByRole("button", { name });
const field = (name: string) => screen.getByRole("textbox", { name });
const type = (name: string, value: string) => fireEvent.change(field(name), { target: { value } });
const click = (name: string) => act(async () => void fireEvent.click(button(name)));
const sent = (n: number) => vi.mocked(mailIpc.mailSend).mock.calls[n]?.[1];

/** One render per second, as the countdown schedules the next one itself. */
async function tick(seconds: number) {
  for (let second = 0; second < seconds; second++) {
    await act(() => vi.advanceTimersByTimeAsync(1000));
  }
}

async function write() {
  await click("Compose");
  type("To", "someone@example.test");
  type("Subject", "Hello");
  type("Message", "Body text");
}

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(accountsIpc.accountsList).mockResolvedValue({
    signInAvailable: true,
    accounts: [account(1), account(2)],
  });
  vi.mocked(mailIpc.mailSend).mockResolvedValue("sent");
});
afterEach(() => {
  vi.useRealTimers();
});

describe("composing", () => {
  it("names the sending account and reports success only after Gmail confirms", async () => {
    let confirm: (r: SendResult) => void = () => undefined;
    vi.mocked(mailIpc.mailSend).mockReturnValue(new Promise((r) => (confirm = r)));
    await start();
    await click("Compose");
    expect(screen.getByRole("combobox", { name: "From" })).toHaveValue("1");
    expect(button("Send")).toBeDisabled();
    fireEvent.change(screen.getByRole("combobox", { name: "From" }), { target: { value: "2" } });
    type("To", "someone@example.test");
    await click("Send");

    expect(mailIpc.mailSend).toHaveBeenCalledWith(
      2,
      expect.objectContaining({ to: "someone@example.test", replyTo: null }),
    );
    expect(screen.getByText("Sending…")).toBeInTheDocument();
    expect(screen.queryByText("Message sent.")).not.toBeInTheDocument();
    await act(async () => confirm("sent"));
    expect(screen.getByText("Message sent.")).toBeInTheDocument();
    await click("Dismiss");
    expect(screen.queryByText("Message sent.")).not.toBeInTheDocument();
  });

  it("holds the message for the chosen delay and gives it back on Undo", async () => {
    await start(5);
    await write();
    vi.useFakeTimers();
    await click("Send");
    expect(screen.getByText("Sending from user1@example.test in 5 s.")).toBeInTheDocument();
    expect(button("Compose")).toBeDisabled();
    await tick(2);
    expect(screen.getByText("Sending from user1@example.test in 3 s.")).toBeInTheDocument();
    await click("Undo");
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    expect(mailIpc.mailSend).not.toHaveBeenCalled();
    expect(field("Message")).toHaveValue("Body text");

    await click("Send");
    await tick(5);
    expect(mailIpc.mailSend).toHaveBeenCalledTimes(1);
  });

  it("keeps a message that failed and retries it under the same id", async () => {
    vi.mocked(mailIpc.mailSend).mockRejectedValueOnce(
      new IpcError("network_unavailable", "No connection."),
    );
    await start();
    await write();
    await click("Send");
    expect(screen.getByText(/Not sent\./)).toHaveTextContent("No connection.");
    expect(screen.queryByText("Message sent.")).not.toBeInTheDocument();
    expect(button("Compose")).toBeDisabled();

    await click("Open message");
    expect(field("Message")).toHaveValue("Body text");
    await click("Send");
    expect(sent(1)?.clientId).toBe(sent(0)?.clientId);
    expect(screen.getByText("Message sent.")).toBeInTheDocument();
  });

  it("warns instead of retrying when Gmail never confirms", async () => {
    vi.mocked(mailIpc.mailSend).mockResolvedValue("unknown");
    await start();
    await write();
    await click("Send");
    expect(screen.getByText(/may have been sent: check Sent/)).toBeInTheDocument();
    expect(mailIpc.mailSend).toHaveBeenCalledTimes(1);

    // Unchanged, it is the same message, so Rust looks for it before sending.
    await click("Open message");
    expect(screen.getByText(/may already have been sent/)).toBeInTheDocument();
    await click("Send");
    expect(sent(1)?.clientId).toBe(sent(0)?.clientId);

    // Changed, it is a new one and must not be mistaken for the first.
    await click("Open message");
    type("Message", "Other text");
    await click("Send");
    expect(sent(2)?.clientId).not.toBe(sent(0)?.clientId);
  });

  it("replies from the account that holds the conversation", async () => {
    vi.mocked(mailIpc.mailComposePrefill).mockResolvedValue({
      to: "them@example.test",
      cc: "",
      subject: "Re: Hi",
      body: "\n\n> earlier",
    });
    await start();
    await click("Answer");
    expect(mailIpc.mailComposePrefill).toHaveBeenCalledWith(2, "t1", "m1", "reply");
    expect(screen.queryByRole("combobox", { name: "From" })).not.toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "Reply" })).toHaveTextContent("user2@example.test");
    expect(field("Message")).toHaveFocus();
    // The history is folded away, and still goes with the reply.
    expect(field("Message")).toHaveValue("");
    type("Message", "My answer\n");
    await click("Send");
    expect(mailIpc.mailSend).toHaveBeenCalledWith(
      2,
      expect.objectContaining({
        body: "My answer\n\n> earlier",
        replyTo: { threadId: "t1", messageId: "m1" },
      }),
    );
  });

  it("unfolds the quoted text so it can be edited or removed", async () => {
    vi.mocked(mailIpc.mailComposePrefill).mockResolvedValue({
      to: "them@example.test",
      cc: "",
      subject: "Re: Hi",
      body: "\n\n> earlier",
    });
    await start();
    await click("Answer");
    await click("Show quoted text");
    expect(field("Message")).toHaveValue("\n\n> earlier");
    expect(screen.queryByRole("button", { name: "Show quoted text" })).not.toBeInTheDocument();

    // It folds back as long as it is untouched.
    type("Message", "Hello\n\n> earlier");
    await click("Hide quoted text");
    expect(field("Message")).toHaveValue("Hello");
    await click("Show quoted text");
    expect(field("Message")).toHaveValue("Hello\n\n> earlier");

    // Once edited it cannot be separated again.
    type("Message", "Only this");
    expect(screen.queryByRole("button", { name: /quoted text/ })).not.toBeInTheDocument();
    await click("Send");
    expect(sent(0)?.body).toBe("Only this");
  });

  it("forwards as a new conversation and says attachments are left out", async () => {
    vi.mocked(mailIpc.mailComposePrefill).mockResolvedValue({
      to: "",
      cc: "",
      subject: "Fwd: Hi",
      body: "quoted",
    });
    await start();
    await click("Pass on");
    expect(screen.getByRole("dialog", { name: "Forward" })).toHaveTextContent(
      "Attachments are not forwarded yet.",
    );
    type("To", "them@example.test");
    await click("Send");
    expect(sent(0)?.replyTo).toBeNull();
  });

  it("asks before discarding something that was typed", async () => {
    await start();
    await click("Compose");
    await click("Discard");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    await write();
    await click("Discard");
    await click("Cancel");
    expect(field("Message")).toHaveValue("Body text");
    await click("Discard");
    const confirm = within(screen.getByRole("alertdialog"));
    fireEvent.click(confirm.getByRole("button", { name: "Discard" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("opens with C, but not while typing", async () => {
    await start();
    fireEvent.keyDown(screen.getByRole("textbox", { name: "elsewhere" }), { key: "c" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    fireEvent.keyDown(document.body, { key: "c" });
    expect(screen.getByRole("dialog", { name: "New message" })).toBeInTheDocument();
  });
});
