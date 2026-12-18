import { useEffect, useState } from "react";
import { strings } from "../i18n/strings";
import type { NotifyMode } from "../ipc/settings";
import { startupGet, startupSet } from "../ipc/startup";
import type { StartupStatus } from "../ipc/startup";
import { Banner } from "../ui/Banner";
import { useInboxSettings } from "./InboxSettingsProvider";

/** The same values Rust accepts. */
const INTERVALS = [10, 30, 60, 120, 300] as const;
const MODES: readonly NotifyMode[] = ["full", "private", "off"];

export function NotificationsPanel() {
  const {
    syncIntervalSeconds,
    notifications,
    closeToTray,
    setSyncInterval,
    setNotifications,
    setCloseToTray,
  } = useInboxSettings();
  const [failed, setFailed] = useState(false);
  // Windows holds this choice, so it is read from there and not from settings.
  const [startup, setStartup] = useState<StartupStatus | null>(null);

  useEffect(() => {
    let cancelled = false;
    startupGet()
      .then((status) => {
        if (!cancelled) setStartup(status);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  async function save(change: Promise<void>) {
    try {
      await change;
      setFailed(false);
    } catch {
      // The controls keep reflecting the saved value.
      setFailed(true);
    }
  }

  return (
    <div className="rl-settings__panel">
      <h1 className="rl-headline-lg">{strings.settings.notifications}</h1>
      {failed ? <Banner tone="error">{strings.notifications.saveFailed}</Banner> : null}

      <fieldset className="rl-themes rl-themes--two">
        <legend className="rl-title-md">{strings.notifications.interval}</legend>
        <p className="rl-body-sm rl-muted" style={{ gridColumn: "1 / -1" }}>
          {strings.notifications.intervalHelp}
        </p>
        {INTERVALS.map((seconds) => (
          <label key={seconds} className="rl-theme-option">
            <input
              type="radio"
              name="sync-interval"
              checked={syncIntervalSeconds === seconds}
              onChange={() => void save(setSyncInterval(seconds))}
            />
            <span className="rl-label-lg">{strings.notifications.every(seconds)}</span>
          </label>
        ))}
      </fieldset>

      <fieldset className="rl-themes">
        <legend className="rl-title-md">{strings.notifications.toasts}</legend>
        <p className="rl-body-sm rl-muted" style={{ gridColumn: "1 / -1" }}>
          {strings.notifications.toastsHelp}
        </p>
        {MODES.map((mode) => (
          <label key={mode} className="rl-theme-option">
            <input
              type="radio"
              name="notify-mode"
              checked={notifications === mode}
              onChange={() => void save(setNotifications(mode))}
            />
            <span className="rl-label-lg">{strings.notifications[mode].label}</span>
            <span className="rl-body-sm rl-muted">{strings.notifications[mode].help}</span>
          </label>
        ))}
      </fieldset>

      <label className="rl-theme-option" style={{ maxWidth: 520 }}>
        <input
          type="checkbox"
          checked={closeToTray}
          onChange={(e) => void save(setCloseToTray(e.target.checked))}
        />
        <span className="rl-label-lg">{strings.notifications.closeToTray}</span>
        <span className="rl-body-sm rl-muted">{strings.notifications.closeToTrayHelp}</span>
      </label>

      {startup ? (
        <label className="rl-theme-option" style={{ maxWidth: 520 }}>
          <input
            type="checkbox"
            checked={startup.enabled}
            disabled={!startup.available}
            onChange={(e) => void save(startupSet(e.target.checked).then(setStartup))}
          />
          <span className="rl-label-lg">{strings.notifications.startup}</span>
          <span className="rl-body-sm rl-muted">
            {startup.available
              ? strings.notifications.startupHelp
              : strings.notifications.startupUnavailable}
          </span>
        </label>
      ) : null}
    </div>
  );
}
