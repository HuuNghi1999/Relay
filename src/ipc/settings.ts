import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { call } from "./client";
import type { AfterSave } from "./generated/AfterSave";
import type { InboxCategory } from "./generated/InboxCategory";
import type { InboxLayout } from "./generated/InboxLayout";
import type { NotifyMode } from "./generated/NotifyMode";
import type { Settings } from "./generated/Settings";
import type { Theme } from "./generated/Theme";

export type { AfterSave, InboxCategory, InboxLayout, NotifyMode, Settings, Theme };

export const DEFAULT_SETTINGS: Settings = {
  theme: "system",
  inboxLayout: "categories",
  hiddenCategories: [],
  loadRemoteImages: false,
  undoSendSeconds: 10,
  afterSave: "show",
  cacheLimitMb: 500,
  syncIntervalSeconds: 60,
  notifications: "full",
  closeToTray: true,
};

const THEMES: ReadonlySet<string> = new Set<Theme>(["light", "dark", "system"]);

const AFTER_SAVE: ReadonlySet<string> = new Set<AfterSave>(["show", "folder", "nothing"]);

const NOTIFY_MODES: ReadonlySet<string> = new Set<NotifyMode>(["full", "private", "off"]);

const LAYOUTS: ReadonlySet<string> = new Set<InboxLayout>(["categories", "single"]);
const HIDEABLE: ReadonlySet<string> = new Set<InboxCategory>([
  "promotions",
  "social",
  "updates",
  "forums",
]);

const oneOf = (set: ReadonlySet<string>, value: unknown) =>
  typeof value === "string" && set.has(value);

export function isSettings(value: unknown): value is Settings {
  if (typeof value !== "object" || value === null) return false;
  const { theme, inboxLayout, hiddenCategories, loadRemoteImages } = value as Record<
    string,
    unknown
  >;
  return (
    oneOf(THEMES, theme) &&
    oneOf(LAYOUTS, inboxLayout) &&
    typeof loadRemoteImages === "boolean" &&
    typeof (value as Record<string, unknown>).undoSendSeconds === "number" &&
    oneOf(AFTER_SAVE, (value as Record<string, unknown>).afterSave) &&
    typeof (value as Record<string, unknown>).cacheLimitMb === "number" &&
    typeof (value as Record<string, unknown>).syncIntervalSeconds === "number" &&
    oneOf(NOTIFY_MODES, (value as Record<string, unknown>).notifications) &&
    typeof (value as Record<string, unknown>).closeToTray === "boolean" &&
    Array.isArray(hiddenCategories) &&
    hiddenCategories.every((c) => oneOf(HIDEABLE, c))
  );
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

export function settingsSetInboxLayout(layout: InboxLayout): Promise<Settings> {
  return validated(call("settings_set_inbox_layout", { layout }));
}

export function settingsSetHiddenCategories(hidden: InboxCategory[]): Promise<Settings> {
  return validated(call("settings_set_hidden_categories", { hidden }));
}

export function settingsSetLoadRemoteImages(load: boolean): Promise<Settings> {
  return validated(call("settings_set_load_remote_images", { load }));
}

export function settingsSetAfterSave(choice: AfterSave): Promise<Settings> {
  return validated(call("settings_set_after_save", { choice }));
}

export function settingsSetSyncInterval(seconds: number): Promise<Settings> {
  return validated(call("settings_set_sync_interval", { seconds }));
}

export function settingsSetNotifications(mode: NotifyMode): Promise<Settings> {
  return validated(call("settings_set_notifications", { mode }));
}

export function settingsSetCloseToTray(enabled: boolean): Promise<Settings> {
  return validated(call("settings_set_close_to_tray", { enabled }));
}

export function settingsSetUndoSend(seconds: number): Promise<Settings> {
  return validated(call("settings_set_undo_send", { seconds }));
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
