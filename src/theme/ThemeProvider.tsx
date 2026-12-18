import { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { onSettingsChanged, settingsSetTheme } from "../ipc/settings";
import type { Settings, Theme } from "../ipc/settings";
import { applyTheme, DARK_QUERY, resolveTheme } from "./theme";
import type { ResolvedTheme } from "./theme";

interface ThemeContextValue {
  preference: Theme;
  resolved: ResolvedTheme;
  /** Persists the choice in Rust. Rejects if saving fails; the UI keeps the old theme. */
  setTheme: (theme: Theme) => Promise<void>;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

function systemPrefersDark(): boolean {
  return typeof window.matchMedia === "function" && window.matchMedia(DARK_QUERY).matches;
}

interface ThemeProviderProps {
  initial: Pick<Settings, "theme">;
  children: ReactNode;
}

export function ThemeProvider({ initial, children }: ThemeProviderProps) {
  const [preference, setPreference] = useState<Theme>(initial.theme);
  const [systemDark, setSystemDark] = useState<boolean>(systemPrefersDark);

  // Follow Windows appearance live while the preference is "system".
  useEffect(() => {
    if (typeof window.matchMedia !== "function") return;
    const query = window.matchMedia(DARK_QUERY);
    const onChange = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  }, []);

  // Pick up changes made elsewhere (another window) without a restart.
  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    onSettingsChanged((s) => setPreference(s.theme))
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

  const resolved = resolveTheme(preference, systemDark);
  useEffect(() => applyTheme(resolved), [resolved]);

  const setTheme = useCallback(async (theme: Theme) => {
    const saved = await settingsSetTheme(theme);
    setPreference(saved.theme);
  }, []);

  const value = useMemo(
    () => ({ preference, resolved, setTheme }),
    [preference, resolved, setTheme],
  );
  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

export function useTheme(): ThemeContextValue {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error("useTheme must be used inside ThemeProvider");
  return ctx;
}
