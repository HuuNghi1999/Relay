import { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import {
  onSettingsChanged,
  settingsSetAfterSave,
  settingsSetCloseToTray,
  settingsSetNotifications,
  settingsSetSyncInterval,
  settingsSetHiddenCategories,
  settingsSetInboxLayout,
  settingsSetLoadRemoteImages,
  settingsSetUndoSend,
} from "../ipc/settings";
import type { AfterSave, InboxCategory, InboxLayout, NotifyMode, Settings } from "../ipc/settings";

/** Mail preferences; the theme has its own provider. */
type InboxSettings = Pick<
  Settings,
  | "inboxLayout"
  | "hiddenCategories"
  | "loadRemoteImages"
  | "undoSendSeconds"
  | "afterSave"
  | "syncIntervalSeconds"
  | "notifications"
  | "closeToTray"
>;

interface InboxSettingsValue extends InboxSettings {
  /** All persist in Rust and reject if saving fails; the old choice stays. */
  setLayout: (layout: InboxLayout) => Promise<void>;
  setHidden: (hidden: InboxCategory[]) => Promise<void>;
  setLoadImages: (load: boolean) => Promise<void>;
  setUndoSend: (seconds: number) => Promise<void>;
  setAfterSave: (choice: AfterSave) => Promise<void>;
  setSyncInterval: (seconds: number) => Promise<void>;
  setNotifications: (mode: NotifyMode) => Promise<void>;
  setCloseToTray: (enabled: boolean) => Promise<void>;
}

const Context = createContext<InboxSettingsValue | null>(null);

export function InboxSettingsProvider({
  initial,
  children,
}: {
  initial: InboxSettings;
  children: ReactNode;
}) {
  const [settings, setSettings] = useState<InboxSettings>(initial);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    onSettingsChanged(setSettings)
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => undefined); // no cross-window sync without the Tauri runtime
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  const setLayout = useCallback(async (layout: InboxLayout) => {
    setSettings(await settingsSetInboxLayout(layout));
  }, []);
  const setHidden = useCallback(async (hidden: InboxCategory[]) => {
    setSettings(await settingsSetHiddenCategories(hidden));
  }, []);

  const setLoadImages = useCallback(async (load: boolean) => {
    setSettings(await settingsSetLoadRemoteImages(load));
  }, []);

  const setUndoSend = useCallback(async (seconds: number) => {
    setSettings(await settingsSetUndoSend(seconds));
  }, []);

  const setAfterSave = useCallback(async (choice: AfterSave) => {
    setSettings(await settingsSetAfterSave(choice));
  }, []);

  const setSyncInterval = useCallback(async (seconds: number) => {
    setSettings(await settingsSetSyncInterval(seconds));
  }, []);

  const setNotifications = useCallback(async (mode: NotifyMode) => {
    setSettings(await settingsSetNotifications(mode));
  }, []);

  const setCloseToTray = useCallback(async (enabled: boolean) => {
    setSettings(await settingsSetCloseToTray(enabled));
  }, []);

  const value = useMemo(
    () => ({
      inboxLayout: settings.inboxLayout,
      hiddenCategories: settings.hiddenCategories,
      loadRemoteImages: settings.loadRemoteImages,
      undoSendSeconds: settings.undoSendSeconds,
      afterSave: settings.afterSave,
      syncIntervalSeconds: settings.syncIntervalSeconds,
      notifications: settings.notifications,
      closeToTray: settings.closeToTray,
      setSyncInterval,
      setNotifications,
      setCloseToTray,
      setLayout,
      setHidden,
      setLoadImages,
      setUndoSend,
      setAfterSave,
    }),
    [
      settings,
      setLayout,
      setHidden,
      setLoadImages,
      setUndoSend,
      setAfterSave,
      setSyncInterval,
      setNotifications,
      setCloseToTray,
    ],
  );
  return <Context.Provider value={value}>{children}</Context.Provider>;
}

export function useInboxSettings(): InboxSettingsValue {
  const value = useContext(Context);
  if (!value) throw new Error("useInboxSettings must be used inside InboxSettingsProvider");
  return value;
}
