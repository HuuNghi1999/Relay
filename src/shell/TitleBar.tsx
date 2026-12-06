import { Copy, Mail, Minus, Square, X } from "lucide-react";
import { useEffect, useState } from "react";
import { strings } from "../i18n/strings";
import { windowControls } from "../ipc/windowControls";
import { StatusPill } from "../ui/StatusPill";
import type { PillTone } from "../ui/StatusPill";

interface TitleBarProps {
  /** Active account label shown next to the brand. */
  accountLabel: string;
  syncLabel: string;
  syncTone?: PillTone;
}

/**
 * Custom 36px title bar from the design. The bar itself is the drag region;
 * the window buttons are real buttons so they stay clickable and keyboard-reachable.
 */
export function TitleBar({ accountLabel, syncLabel, syncTone = "neutral" }: TitleBarProps) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    const refresh = () => {
      windowControls
        .isMaximized()
        .then((value) => {
          if (!cancelled) setMaximized(value);
        })
        .catch(() => undefined); // cosmetic: keep the last known icon
    };
    refresh();
    void windowControls
      .onResized(refresh)
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  return (
    <header className="rl-titlebar" data-tauri-drag-region>
      <div className="rl-titlebar__left" data-tauri-drag-region>
        <div className="rl-titlebar__brand">
          <span className="rl-titlebar__logo" aria-hidden="true">
            <Mail size={13} />
          </span>
          <span className="rl-title-md">{strings.app.name}</span>
        </div>
        <span className="rl-titlebar__divider" aria-hidden="true" />
        <span className="rl-body-sm rl-titlebar__account">{accountLabel}</span>
        <StatusPill tone={syncTone} label={syncLabel} />
      </div>
      <div className="rl-titlebar__controls">
        <button
          type="button"
          className="rl-titlebar__control"
          aria-label={strings.titleBar.minimize}
          onClick={() => void windowControls.minimize()}
        >
          <Minus size={16} />
        </button>
        <button
          type="button"
          className="rl-titlebar__control"
          aria-label={maximized ? strings.titleBar.restore : strings.titleBar.maximize}
          onClick={() => void windowControls.toggleMaximize()}
        >
          {maximized ? <Copy size={14} /> : <Square size={14} />}
        </button>
        <button
          type="button"
          className="rl-titlebar__control rl-titlebar__control--close"
          aria-label={strings.titleBar.close}
          onClick={() => void windowControls.close()}
        >
          <X size={16} />
        </button>
      </div>
    </header>
  );
}
