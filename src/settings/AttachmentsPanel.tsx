import { useState } from "react";
import { strings } from "../i18n/strings";
import type { AfterSave } from "../ipc/settings";
import { Banner } from "../ui/Banner";
import { useInboxSettings } from "./InboxSettingsProvider";

const CHOICES: readonly AfterSave[] = ["show", "folder", "nothing"];

export function AttachmentsPanel() {
  const { afterSave, setAfterSave } = useInboxSettings();
  const [failed, setFailed] = useState(false);

  async function choose(choice: AfterSave) {
    try {
      await setAfterSave(choice);
      setFailed(false);
    } catch {
      // The controls keep reflecting the saved value.
      setFailed(true);
    }
  }

  return (
    <div className="rl-settings__panel">
      <h1 className="rl-headline-lg">{strings.settings.attachments}</h1>
      {failed ? <Banner tone="error">{strings.attachmentSettings.saveFailed}</Banner> : null}
      <fieldset className="rl-themes">
        <legend className="rl-title-md">{strings.attachmentSettings.afterSaving}</legend>
        <p className="rl-body-sm rl-muted" style={{ gridColumn: "1 / -1" }}>
          {strings.attachmentSettings.afterSavingHelp}
        </p>
        {CHOICES.map((choice) => (
          <label key={choice} className="rl-theme-option">
            <input
              type="radio"
              name="after-save"
              checked={afterSave === choice}
              onChange={() => void choose(choice)}
            />
            <span className="rl-label-lg">{strings.attachmentSettings[choice].label}</span>
            <span className="rl-body-sm rl-muted">{strings.attachmentSettings[choice].help}</span>
          </label>
        ))}
      </fieldset>
    </div>
  );
}
