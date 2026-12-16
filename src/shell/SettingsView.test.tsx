import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { installMatchMedia } from "../test/matchMedia";

vi.mock("../ipc/settings", () => ({
  onSettingsChanged: vi.fn(() => Promise.resolve(() => undefined)),
  settingsSetTheme: vi.fn(),
}));

import { IpcError } from "../ipc/client";
import { settingsSetTheme } from "../ipc/settings";
import { ThemeProvider } from "../theme/ThemeProvider";
import { SettingsView } from "./SettingsView";

function renderSettings(theme: "light" | "dark" | "system" = "system") {
  installMatchMedia(false);
  render(
    <ThemeProvider initial={{ theme }}>
      <SettingsView />
    </ThemeProvider>,
  );
}

beforeEach(() => vi.mocked(settingsSetTheme).mockReset());

describe("SettingsView appearance", () => {
  it("reflects the saved preference", () => {
    renderSettings("dark");
    expect(screen.getByRole("radio", { name: /Dark mode/ })).toBeChecked();
    expect(screen.getByRole("radio", { name: /Light mode/ })).not.toBeChecked();
  });

  it("saves a new choice and shows it as selected", async () => {
    vi.mocked(settingsSetTheme).mockResolvedValueOnce({
      theme: "light",
      inboxLayout: "categories",
      hiddenCategories: [],
      loadRemoteImages: false,
      undoSendSeconds: 10,
      afterSave: "show",
      syncIntervalSeconds: 60,
      notifications: "full",
      closeToTray: true,
      cacheLimitMb: 500,
    });
    renderSettings("system");
    await userEvent.click(screen.getByRole("radio", { name: /Light mode/ }));
    expect(settingsSetTheme).toHaveBeenCalledWith("light");
    await waitFor(() => expect(screen.getByRole("radio", { name: /Light mode/ })).toBeChecked());
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows an error and keeps the old choice when saving fails", async () => {
    vi.mocked(settingsSetTheme).mockRejectedValueOnce(new IpcError("storage", "Could not save."));
    renderSettings("system");
    await userEvent.click(screen.getByRole("radio", { name: /Dark mode/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/could not save/i);
    expect(screen.getByRole("radio", { name: /System default/ })).toBeChecked();
  });
});
