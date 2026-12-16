import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../ipc/settings", () => ({
  onSettingsChanged: vi.fn(() => Promise.resolve(() => undefined)),
  settingsSetAfterSave: vi.fn(),
}));

import { IpcError } from "../ipc/client";
import { settingsSetAfterSave } from "../ipc/settings";
import type { Settings } from "../ipc/settings";
import { AttachmentsPanel } from "./AttachmentsPanel";
import { InboxSettingsProvider } from "./InboxSettingsProvider";

const base: Settings = {
  theme: "system",
  inboxLayout: "categories",
  hiddenCategories: [],
  loadRemoteImages: false,
  undoSendSeconds: 10,
  afterSave: "show",
  syncIntervalSeconds: 60,
  notifications: "full",
  closeToTray: true,
  cacheLimitMb: 500,
};

function renderPanel() {
  render(
    <InboxSettingsProvider initial={base}>
      <AttachmentsPanel />
    </InboxSettingsProvider>,
  );
}

beforeEach(() => vi.mocked(settingsSetAfterSave).mockReset());

describe("attachment settings", () => {
  it("starts on showing the file and offers the other two choices", () => {
    renderPanel();
    expect(screen.getByRole("radio", { name: /Show in folder/ })).toBeChecked();
    expect(screen.getByRole("radio", { name: /Open folder/ })).not.toBeChecked();
    expect(screen.getByRole("radio", { name: /Do nothing/ })).not.toBeChecked();
  });

  it("saves a new choice and shows it as selected", async () => {
    vi.mocked(settingsSetAfterSave).mockResolvedValueOnce({ ...base, afterSave: "folder" });
    renderPanel();
    await userEvent.click(screen.getByRole("radio", { name: /Open folder/ }));
    expect(settingsSetAfterSave).toHaveBeenCalledWith("folder");
    expect(await screen.findByRole("radio", { name: /Open folder/ })).toBeChecked();
  });

  it("says so and keeps the old choice when saving fails", async () => {
    vi.mocked(settingsSetAfterSave).mockRejectedValueOnce(new IpcError("storage", "no"));
    renderPanel();
    await userEvent.click(screen.getByRole("radio", { name: /Do nothing/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not save your choice");
    expect(screen.getByRole("radio", { name: /Show in folder/ })).toBeChecked();
  });
});
