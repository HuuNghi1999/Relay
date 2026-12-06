import { getCurrentWindow } from "@tauri-apps/api/window";
import type { UnlistenFn } from "@tauri-apps/api/event";

/**
 * Custom title bar controls. Closing goes through the normal close request,
 * so Rust decides between hide-to-tray and exit (see lifecycle.rs).
 *
 * Every function is `async` on purpose: `getCurrentWindow()` throws
 * synchronously when Tauri is absent (e.g. a plain browser). Async turns that
 * into a rejection callers can handle instead of crashing the React tree.
 */
export const windowControls = {
  minimize: async () => getCurrentWindow().minimize(),
  toggleMaximize: async () => getCurrentWindow().toggleMaximize(),
  close: async () => getCurrentWindow().close(),
  isMaximized: async () => getCurrentWindow().isMaximized(),
  onResized: async (handler: () => void): Promise<UnlistenFn> =>
    getCurrentWindow().onResized(() => handler()),
};
