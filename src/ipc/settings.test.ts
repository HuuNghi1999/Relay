import { describe, expect, it } from "vitest";
import { isSettings } from "./settings";

describe("isSettings", () => {
  it("accepts every known theme", () => {
    for (const theme of ["light", "dark", "system"]) {
      expect(isSettings({ theme })).toBe(true);
    }
  });

  it("rejects unknown or missing themes", () => {
    expect(isSettings({ theme: "solarized" })).toBe(false);
    expect(isSettings({})).toBe(false);
    expect(isSettings(null)).toBe(false);
  });
});
