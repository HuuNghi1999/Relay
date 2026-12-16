import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../ipc/settings", () => ({
  onSettingsChanged: vi.fn(() => Promise.resolve(() => undefined)),
  settingsSetSyncInterval: vi.fn(),
  settingsSetNotifications: vi.fn(),
  settingsSetCloseToTray: vi.fn(),
}));

import { IpcError } from "../ipc/client";
import {
  settingsSetCloseToTray,
  settingsSetNotifications,
  settingsSetSyncInterval,
} from "../ipc/settings";
import type { Settings } from "../ipc/settings";
import { InboxSettingsProvider } from "./InboxSettingsProvider";
import { NotificationsPanel } from "./NotificationsPanel";

const base: Settings = {
  theme: "system",
  inboxLayout: "categories",
  hiddenCategories: [],
  loadRemoteImages: false,
  undoSendSeconds: 10,
  afterSave: "show",
  cacheLimitMb: 500,
  syncIntervalSeconds: 60,
  notifications: "full",
  closeToTray: true,
};

function renderPanel() {
  render(
    <InboxSettingsProvider initial={base}>
      <NotificationsPanel />
    </InboxSettingsProvider>,
  );
}

beforeEach(() => {
  vi.mocked(settingsSetSyncInterval).mockReset();
  vi.mocked(settingsSetNotifications).mockReset();
  vi.mocked(settingsSetCloseToTray).mockReset();
});

describe("notification settings", () => {
  it("shows the saved choices", () => {
    renderPanel();
    expect(screen.getByRole("radio", { name: "Every minute" })).toBeChecked();
    expect(screen.getByRole("radio", { name: /Sender and subject/ })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: /Keep running in the tray/ })).toBeChecked();
  });

  it("offers checking every 10 seconds", async () => {
    vi.mocked(settingsSetSyncInterval).mockResolvedValue({ ...base, syncIntervalSeconds: 10 });
    renderPanel();
    await userEvent.click(screen.getByRole("radio", { name: "Every 10 seconds" }));
    expect(settingsSetSyncInterval).toHaveBeenCalledWith(10);
    expect(await screen.findByRole("radio", { name: "Every 10 seconds" })).toBeChecked();
  });

  it("saves a new check interval", async () => {
    vi.mocked(settingsSetSyncInterval).mockResolvedValue({ ...base, syncIntervalSeconds: 300 });
    renderPanel();
    await userEvent.click(screen.getByRole("radio", { name: "Every 5 minutes" }));
    expect(settingsSetSyncInterval).toHaveBeenCalledWith(300);
    expect(await screen.findByRole("radio", { name: "Every 5 minutes" })).toBeChecked();
  });

  it("switches to the private notification and to off", async () => {
    vi.mocked(settingsSetNotifications).mockResolvedValue({ ...base, notifications: "private" });
    renderPanel();
    await userEvent.click(screen.getByRole("radio", { name: /Only the number/ }));
    expect(settingsSetNotifications).toHaveBeenCalledWith("private");
    await userEvent.click(screen.getByRole("radio", { name: /^Off/ }));
    expect(settingsSetNotifications).toHaveBeenCalledWith("off");
  });

  it("turns closing to the tray off", async () => {
    vi.mocked(settingsSetCloseToTray).mockResolvedValue({ ...base, closeToTray: false });
    renderPanel();
    await userEvent.click(screen.getByRole("checkbox", { name: /Keep running in the tray/ }));
    expect(settingsSetCloseToTray).toHaveBeenCalledWith(false);
  });

  it("says so and keeps the saved choice when saving fails", async () => {
    vi.mocked(settingsSetSyncInterval).mockRejectedValue(new IpcError("storage", "no"));
    renderPanel();
    await userEvent.click(screen.getByRole("radio", { name: "Every 5 minutes" }));
    expect(await screen.findByText("Could not save your choice. Try again.")).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Every minute" })).toBeChecked();
  });
});
