import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { call } from "./client";
import type { Settings } from "./generated/Settings";
import type { Theme } from "./generated/Theme";

export type { Settings, Theme };

export const DEFAULT_SETTINGS: Settings = { theme: "system" };

const THEMES: ReadonlySet<string> = new Set<Theme>(["light", "dark", "system"]);

export function isSettings(value: unknown): value is Settings {
  if (typeof value !== "object" || value === null) return false;
  const theme = (value as Record<string, unknown>).theme;
  return typeof theme === "string" && THEMES.has(theme);
}

async function validated(promise: Promise<unknown>): Promise<Settings> {
  const raw = await promise;
  if (!isSettings(raw)) throw new Error("Unexpected settings payload");
  return raw;
}

export function settingsGet(): Promise<Settings> {
  return validated(call("settings_get"));
}

export function settingsSetTheme(theme: Theme): Promise<Settings> {
  return validated(call("settings_set_theme", { theme }));
}

/** Subscribes to settings changes made anywhere (including other windows). */
export async function onSettingsChanged(
  handler: (settings: Settings) => void,
): Promise<UnlistenFn> {
  // async so a missing Tauri runtime becomes a rejection, not a synchronous throw
  return listen<unknown>("settings://changed", (event) => {
    if (isSettings(event.payload)) handler(event.payload);
  });
}
