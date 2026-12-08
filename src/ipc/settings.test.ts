import { describe, expect, it } from "vitest";
import { DEFAULT_SETTINGS, isSettings } from "./settings";

describe("isSettings", () => {
  it("accepts every theme and layout", () => {
    for (const theme of ["light", "dark", "system"]) {
      expect(isSettings({ ...DEFAULT_SETTINGS, theme })).toBe(true);
    }
    expect(
      isSettings({ ...DEFAULT_SETTINGS, inboxLayout: "single", hiddenCategories: ["social"] }),
    ).toBe(true);
  });

  it("rejects anything unexpected", () => {
    expect(isSettings({ ...DEFAULT_SETTINGS, theme: "solarized" })).toBe(false);
    expect(isSettings({ ...DEFAULT_SETTINGS, inboxLayout: "grid" })).toBe(false);
    expect(isSettings({ ...DEFAULT_SETTINGS, hiddenCategories: ["primary"] })).toBe(false);
    expect(isSettings({ theme: "light" })).toBe(false);
    expect(isSettings({})).toBe(false);
    expect(isSettings(null)).toBe(false);
  });
});
