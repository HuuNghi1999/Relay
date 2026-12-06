import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

vi.mock("../ipc/windowControls", () => ({
  windowControls: {
    minimize: vi.fn(() => Promise.resolve()),
    toggleMaximize: vi.fn(() => Promise.resolve()),
    close: vi.fn(() => Promise.resolve()),
    isMaximized: vi.fn(() => Promise.resolve(false)),
    onResized: vi.fn(() => Promise.resolve(() => undefined)),
  },
}));

import { windowControls } from "../ipc/windowControls";
import { TitleBar } from "./TitleBar";

describe("TitleBar", () => {
  it("shows the active account and sync state", () => {
    render(<TitleBar accountLabel="No account connected" syncLabel="Not syncing" />);
    expect(screen.getByText("No account connected")).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Not syncing");
  });

  it("wires the three window buttons", async () => {
    render(<TitleBar accountLabel="a" syncLabel="s" />);
    await userEvent.click(screen.getByRole("button", { name: "Minimize window" }));
    await userEvent.click(screen.getByRole("button", { name: "Maximize window" }));
    await userEvent.click(screen.getByRole("button", { name: "Close window" }));
    expect(windowControls.minimize).toHaveBeenCalledTimes(1);
    expect(windowControls.toggleMaximize).toHaveBeenCalledTimes(1);
    expect(windowControls.close).toHaveBeenCalledTimes(1);
  });

  it("still renders when the window API is unavailable", async () => {
    vi.mocked(windowControls.isMaximized).mockRejectedValueOnce(new Error("no tauri"));
    vi.mocked(windowControls.onResized).mockRejectedValueOnce(new Error("no tauri"));
    render(<TitleBar accountLabel="a" syncLabel="s" />);
    expect(await screen.findByRole("button", { name: "Close window" })).toBeInTheDocument();
  });

  it("marks the bar as a drag region", () => {
    const { container } = render(<TitleBar accountLabel="a" syncLabel="s" />);
    expect(container.querySelector("[data-tauri-drag-region]")).not.toBeNull();
  });
});
