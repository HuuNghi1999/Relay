import { describe, expect, it } from "vitest";
import { isSpikeReport } from "./spikes";

describe("isSpikeReport", () => {
  it("accepts a well-formed report", () => {
    expect(isSpikeReport({ name: "sqlite", ok: true, detail: "fine" })).toBe(true);
  });

  it("rejects malformed payloads", () => {
    expect(isSpikeReport(null)).toBe(false);
    expect(isSpikeReport("x")).toBe(false);
    expect(isSpikeReport({ name: "x", ok: "yes", detail: "d" })).toBe(false);
    expect(isSpikeReport({ name: "x", ok: true })).toBe(false);
  });
});
