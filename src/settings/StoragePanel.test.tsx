import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../ipc/cache", () => ({
  CACHE_LIMITS: [0, 100, 250, 500, 1000],
  cacheStatus: vi.fn(),
  cacheClear: vi.fn(),
  cacheSetLimit: vi.fn(),
}));

import { cacheClear, cacheSetLimit, cacheStatus } from "../ipc/cache";
import type { CacheStatus } from "../ipc/cache";
import { StoragePanel } from "./StoragePanel";

const kept: CacheStatus = { available: true, threads: 12, bytes: 3 * 1024 * 1024, limitMb: 500 };

beforeEach(() => {
  vi.mocked(cacheStatus).mockReset().mockResolvedValue(kept);
  vi.mocked(cacheClear).mockReset().mockResolvedValue(null);
  vi.mocked(cacheSetLimit)
    .mockReset()
    .mockResolvedValue({} as never);
});

describe("storage settings", () => {
  it("says what is kept and the current limit", async () => {
    render(<StoragePanel />);
    expect(await screen.findByText("12 conversations kept, 3.0 MB.")).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "500 MB" })).toBeChecked();
    expect(screen.getByRole("radio", { name: "Off: keep nothing" })).not.toBeChecked();
    expect(screen.getByText(/Clearing it never deletes mail from Gmail/)).toBeInTheDocument();
  });

  it("saves a new limit and reads the numbers again", async () => {
    render(<StoragePanel />);
    await userEvent.click(await screen.findByRole("radio", { name: "100 MB" }));
    expect(cacheSetLimit).toHaveBeenCalledWith(100);
    await waitFor(() => expect(cacheStatus).toHaveBeenCalledTimes(2));
  });

  it("asks before clearing, and keeps everything on Cancel", async () => {
    render(<StoragePanel />);
    await userEvent.click(await screen.findByRole("button", { name: "Clear local copy" }));
    expect(screen.getByRole("alertdialog")).toHaveTextContent("Mail in Gmail is not affected");
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(cacheClear).not.toHaveBeenCalled();
  });

  it("clears the local copy once confirmed", async () => {
    render(<StoragePanel />);
    await userEvent.click(await screen.findByRole("button", { name: "Clear local copy" }));
    await userEvent.click(
      screen.getByRole("alertdialog").querySelector("button:last-of-type") as HTMLElement,
    );
    await waitFor(() => expect(cacheClear).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(cacheStatus).toHaveBeenCalledTimes(2));
  });

  it("has nothing to clear when nothing is kept", async () => {
    vi.mocked(cacheStatus).mockResolvedValue({ ...kept, threads: 0, bytes: 0 });
    render(<StoragePanel />);
    expect(await screen.findByRole("button", { name: "Clear local copy" })).toBeDisabled();
  });

  it("explains when this device cannot keep mail protected", async () => {
    vi.mocked(cacheStatus).mockResolvedValue({
      available: false,
      threads: 0,
      bytes: 0,
      limitMb: 0,
    });
    render(<StoragePanel />);
    expect(await screen.findByText(/cannot keep mail protected/)).toBeInTheDocument();
    expect(screen.queryByRole("radio")).not.toBeInTheDocument();
  });

  it("reports a failure to read or change", async () => {
    vi.mocked(cacheStatus).mockRejectedValue(new Error("x"));
    render(<StoragePanel />);
    expect(await screen.findByText(/Could not read or change the local copy/)).toBeInTheDocument();
  });
});
