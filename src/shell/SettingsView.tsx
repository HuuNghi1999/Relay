import { useState } from "react";
import { AccountsPanel } from "../accounts/AccountsPanel";
import { strings } from "../i18n/strings";
import type { Theme } from "../ipc/settings";
import { AttachmentsPanel } from "../settings/AttachmentsPanel";
import { InboxPanel } from "../settings/InboxPanel";
import { NotificationsPanel } from "../settings/NotificationsPanel";
import { SendingPanel } from "../settings/SendingPanel";
import { StoragePanel } from "../settings/StoragePanel";
import { useTheme } from "../theme/ThemeProvider";
import { Banner } from "../ui/Banner";

const OPTIONS: ReadonlyArray<{ value: Theme; label: string; help: string }> = [
  { value: "light", ...strings.settings.light },
  { value: "dark", ...strings.settings.dark },
  { value: "system", ...strings.settings.system },
];

const SECTIONS = [
  "appearance",
  "inbox",
  "sending",
  "attachments",
  "notifications",
  "storage",
  "accounts",
] as const;
type Section = (typeof SECTIONS)[number];

export function SettingsView() {
  const [section, setSection] = useState<Section>("appearance");

  return (
    <div className="rl-settings">
      <nav className="rl-settings__nav" aria-label={strings.settings.nav}>
        {SECTIONS.map((id) => (
          <button
            key={id}
            type="button"
            className="rl-navitem"
            aria-current={section === id ? "page" : undefined}
            onClick={() => setSection(id)}
          >
            <span className="rl-navitem__label rl-label-lg">{strings.settings[id]}</span>
          </button>
        ))}
      </nav>
      {section === "appearance" ? <AppearancePanel /> : null}
      {section === "inbox" ? <InboxPanel /> : null}
      {section === "sending" ? <SendingPanel /> : null}
      {section === "attachments" ? <AttachmentsPanel /> : null}
      {section === "notifications" ? <NotificationsPanel /> : null}
      {section === "storage" ? <StoragePanel /> : null}
      {section === "accounts" ? <AccountsPanel /> : null}
    </div>
  );
}

function AppearancePanel() {
  const { preference, setTheme } = useTheme();
  const [failed, setFailed] = useState(false);

  async function choose(theme: Theme) {
    try {
      await setTheme(theme);
      setFailed(false);
    } catch {
      // Surface the failure; the radio group keeps reflecting the saved value.
      setFailed(true);
    }
  }

  return (
    <div className="rl-settings__panel">
      <h1 className="rl-headline-lg">{strings.settings.heading}</h1>
      <p className="rl-body-md rl-muted">{strings.settings.appliesImmediately}</p>

      {failed ? <Banner tone="error">{strings.settings.saveFailed}</Banner> : null}

      <fieldset className="rl-themes">
        <legend className="rl-title-md">{strings.settings.themeMode}</legend>
        <p className="rl-body-sm rl-muted" style={{ gridColumn: "1 / -1" }}>
          {strings.settings.themeModeHelp}
        </p>
        {OPTIONS.map((option) => (
          <label key={option.value} className="rl-theme-option">
            <input
              type="radio"
              name="theme"
              value={option.value}
              checked={preference === option.value}
              onChange={() => void choose(option.value)}
            />
            <span className="rl-label-lg">{option.label}</span>
            <span className="rl-body-sm rl-muted">{option.help}</span>
          </label>
        ))}
      </fieldset>
    </div>
  );
}
