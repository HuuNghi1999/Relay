import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import { call, IpcError, isAppErrorPayload, toIpcError } from "./client";

describe("isAppErrorPayload", () => {
  it("accepts a known code with a message", () => {
    expect(isAppErrorPayload({ code: "storage", message: "x" })).toBe(true);
  });

  it("rejects unknown codes and malformed values", () => {
    expect(isAppErrorPayload({ code: "nope", message: "x" })).toBe(false);
    expect(isAppErrorPayload({ code: "storage" })).toBe(false);
    expect(isAppErrorPayload("boom")).toBe(false);
    expect(isAppErrorPayload(null)).toBe(false);
  });
});

describe("toIpcError", () => {
  it("keeps the safe code and message from Rust", () => {
    const err = toIpcError({ code: "invalid_input", message: "Unknown theme." });
    expect(err).toBeInstanceOf(IpcError);
    expect(err.code).toBe("invalid_input");
    expect(err.message).toBe("Unknown theme.");
  });

  it("hides anything that is not a structured payload", () => {
    const err = toIpcError(new Error("secret internal detail"));
    expect(err.code).toBe("internal");
    expect(err.message).not.toContain("secret");
  });
});

describe("call", () => {
  it("returns the invoked value", async () => {
    vi.mocked(invoke).mockResolvedValueOnce({ ok: 1 });
    await expect(call("cmd", { a: 1 })).resolves.toEqual({ ok: 1 });
    expect(invoke).toHaveBeenCalledWith("cmd", { a: 1 });
  });

  it("normalizes rejections to IpcError", async () => {
    vi.mocked(invoke).mockRejectedValueOnce({ code: "storage", message: "Could not read." });
    await expect(call("cmd")).rejects.toMatchObject({ name: "IpcError", code: "storage" });
  });
});
