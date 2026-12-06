import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { installMatchMedia } from "../test/matchMedia";

type Handler = (s: { theme: "light" | "dark" | "system" }) => void;
let changedHandler: Handler | undefined;

vi.mock("../ipc/settings", () => ({
  onSettingsChanged: vi.fn((h: Handler) => {
    changedHandler = h;
    return Promise.resolve(() => undefined);
  }),
  settingsSetTheme: vi.fn((theme: "light" | "dark" | "system") => Promise.resolve({ theme })),
}));

import { onSettingsChanged, settingsSetTheme } from "../ipc/settings";
import { ThemeProvider, useTheme } from "./ThemeProvider";

function Probe() {
  const { preference, resolved, setTheme } = useTheme();
  return (
    <div>
      <span data-testid="state">{`${preference}/${resolved}`}</span>
      <button onClick={() => void setTheme("dark")}>dark</button>
    </div>
  );
}

beforeEach(() => {
  delete document.documentElement.dataset.theme;
  changedHandler = undefined;
  vi.mocked(settingsSetTheme).mockClear();
});

describe("ThemeProvider", () => {
  it("applies the stored explicit theme to <html>", () => {
    installMatchMedia(false);
    render(
      <ThemeProvider initial={{ theme: "dark" }}>
        <Probe />
      </ThemeProvider>,
    );
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("follows Windows live while the preference is system", () => {
    const setSystemDark = installMatchMedia(false);
    render(
      <ThemeProvider initial={{ theme: "system" }}>
        <Probe />
      </ThemeProvider>,
    );
    expect(document.documentElement.dataset.theme).toBe("light");
    act(() => setSystemDark(true));
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("ignores OS changes when the user picked an explicit theme", () => {
    const setSystemDark = installMatchMedia(false);
    render(
      <ThemeProvider initial={{ theme: "light" }}>
        <Probe />
      </ThemeProvider>,
    );
    act(() => setSystemDark(true));
    expect(document.documentElement.dataset.theme).toBe("light");
  });

  it("persists a choice through Rust and re-themes without a restart", async () => {
    installMatchMedia(false);
    render(
      <ThemeProvider initial={{ theme: "light" }}>
        <Probe />
      </ThemeProvider>,
    );
    await userEvent.click(screen.getByText("dark"));
    expect(settingsSetTheme).toHaveBeenCalledWith("dark");
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe("dark"));
  });

  it("keeps working when cross-window events are unavailable", async () => {
    installMatchMedia(false);
    vi.mocked(onSettingsChanged).mockRejectedValueOnce(new Error("no tauri"));
    render(
      <ThemeProvider initial={{ theme: "dark" }}>
        <Probe />
      </ThemeProvider>,
    );
    expect(screen.getByTestId("state")).toHaveTextContent("dark/dark");
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("applies a change broadcast from another window", async () => {
    installMatchMedia(false);
    render(
      <ThemeProvider initial={{ theme: "light" }}>
        <Probe />
      </ThemeProvider>,
    );
    await waitFor(() => expect(changedHandler).toBeDefined());
    act(() => changedHandler?.({ theme: "dark" }));
    expect(screen.getByTestId("state")).toHaveTextContent("dark/dark");
  });
});
