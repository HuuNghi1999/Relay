import { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import {
  onSettingsChanged,
  settingsSetAfterSave,
  settingsSetHiddenCategories,
  settingsSetInboxLayout,
  settingsSetLoadRemoteImages,
  settingsSetUndoSend,
} from "../ipc/settings";
import type { AfterSave, InboxCategory, InboxLayout, Settings } from "../ipc/settings";

/** Mail preferences; the theme has its own provider. */
type InboxSettings = Pick<
  Settings,
  "inboxLayout" | "hiddenCategories" | "loadRemoteImages" | "undoSendSeconds" | "afterSave"
>;

interface InboxSettingsValue extends InboxSettings {
  /** All persist in Rust and reject if saving fails; the old choice stays. */
  setLayout: (layout: InboxLayout) => Promise<void>;
  setHidden: (hidden: InboxCategory[]) => Promise<void>;
  setLoadImages: (load: boolean) => Promise<void>;
  setUndoSend: (seconds: number) => Promise<void>;
  setAfterSave: (choice: AfterSave) => Promise<void>;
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

  const value = useMemo(
    () => ({
      inboxLayout: settings.inboxLayout,
      hiddenCategories: settings.hiddenCategories,
      loadRemoteImages: settings.loadRemoteImages,
      undoSendSeconds: settings.undoSendSeconds,
      afterSave: settings.afterSave,
      setLayout,
      setHidden,
      setLoadImages,
      setUndoSend,
      setAfterSave,
    }),
    [settings, setLayout, setHidden, setLoadImages, setUndoSend, setAfterSave],
  );
  return <Context.Provider value={value}>{children}</Context.Provider>;
}

export function useInboxSettings(): InboxSettingsValue {
  const value = useContext(Context);
  if (!value) throw new Error("useInboxSettings must be used inside InboxSettingsProvider");
  return value;
}
