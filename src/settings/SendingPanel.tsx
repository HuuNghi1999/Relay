import { useState } from "react";
import { strings } from "../i18n/strings";
import { Banner } from "../ui/Banner";
import { useInboxSettings } from "./InboxSettingsProvider";

/** The same values Rust accepts. */
const DELAYS = [0, 5, 10, 30] as const;

export function SendingPanel() {
  const { undoSendSeconds, setUndoSend } = useInboxSettings();
  const [failed, setFailed] = useState(false);

  async function choose(seconds: number) {
    try {
      await setUndoSend(seconds);
      setFailed(false);
    } catch {
      // The controls keep reflecting the saved value.
      setFailed(true);
    }
  }

  return (
    <div className="rl-settings__panel">
      <h1 className="rl-headline-lg">{strings.settings.sending}</h1>
      {failed ? <Banner tone="error">{strings.compose.saveFailed}</Banner> : null}
      <fieldset className="rl-themes rl-themes--two">
        <legend className="rl-title-md">{strings.compose.undoSend}</legend>
        <p className="rl-body-sm rl-muted" style={{ gridColumn: "1 / -1" }}>
          {strings.compose.undoSendHelp}
        </p>
        {DELAYS.map((seconds) => (
          <label key={seconds} className="rl-theme-option">
            <input
              type="radio"
              name="undo-send"
              checked={undoSendSeconds === seconds}
              onChange={() => void choose(seconds)}
            />
            <span className="rl-label-lg">{strings.compose.delay(seconds)}</span>
          </label>
        ))}
      </fieldset>
    </div>
  );
}
