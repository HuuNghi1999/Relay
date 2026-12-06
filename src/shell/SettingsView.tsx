import { useState } from "react";
import { strings } from "../i18n/strings";
import type { Theme } from "../ipc/settings";
import { useTheme } from "../theme/ThemeProvider";
import { Banner } from "../ui/Banner";

const OPTIONS: ReadonlyArray<{ value: Theme; label: string; help: string }> = [
  { value: "light", ...strings.settings.light },
  { value: "dark", ...strings.settings.dark },
  { value: "system", ...strings.settings.system },
];

export function SettingsView() {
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
    <div className="rl-settings">
      <nav className="rl-settings__nav" aria-label={strings.settings.nav}>
        <button type="button" className="rl-navitem" aria-current="page">
          <span className="rl-navitem__label rl-label-lg">{strings.settings.appearance}</span>
        </button>
      </nav>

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
    </div>
  );
}
