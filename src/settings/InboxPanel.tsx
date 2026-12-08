import { useState } from "react";
import { strings } from "../i18n/strings";
import type { InboxCategory, InboxLayout } from "../ipc/settings";
import { Banner } from "../ui/Banner";
import { OPTIONAL_CATEGORIES } from "./categories";
import { useInboxSettings } from "./InboxSettingsProvider";

const LAYOUTS: ReadonlyArray<{ value: InboxLayout; label: string; help: string }> = [
  { value: "categories", label: strings.inbox.byCategory, help: strings.inbox.byCategoryHelp },
  { value: "single", label: strings.inbox.allInOne, help: strings.inbox.allInOneHelp },
];

export function InboxPanel() {
  const { inboxLayout, hiddenCategories, loadRemoteImages, setLayout, setHidden, setLoadImages } =
    useInboxSettings();
  const [failed, setFailed] = useState(false);
  const tabsInactive = inboxLayout === "single";

  async function save(change: Promise<void>) {
    try {
      await change;
      setFailed(false);
    } catch {
      // The controls keep reflecting the saved value.
      setFailed(true);
    }
  }

  function toggle(category: InboxCategory, show: boolean) {
    const others = hiddenCategories.filter((c) => c !== category);
    void save(setHidden(show ? others : [...others, category]));
  }

  return (
    <div className="rl-settings__panel">
      <h1 className="rl-headline-lg">{strings.settings.inbox}</h1>

      {failed ? <Banner tone="error">{strings.inbox.saveFailed}</Banner> : null}

      <fieldset className="rl-themes rl-themes--two">
        <legend className="rl-title-md">{strings.inbox.layout}</legend>
        <p className="rl-body-sm rl-muted" style={{ gridColumn: "1 / -1" }}>
          {strings.inbox.layoutHelp}
        </p>
        {LAYOUTS.map((option) => (
          <label key={option.value} className="rl-theme-option">
            <input
              type="radio"
              name="inbox-layout"
              value={option.value}
              checked={inboxLayout === option.value}
              onChange={() => void save(setLayout(option.value))}
            />
            <span className="rl-label-lg">{option.label}</span>
            <span className="rl-body-sm rl-muted">{option.help}</span>
          </label>
        ))}
      </fieldset>

      <h2 className="rl-title-md">{strings.inbox.categoryTabs}</h2>
      <p className="rl-body-sm rl-muted">{strings.inbox.categoryTabsHelp}</p>
      {tabsInactive ? <Banner>{strings.inbox.categoryTabsInactive}</Banner> : null}
      <ul className="rl-toggles">
        <li className="rl-toggle rl-body-md">
          <span>{strings.inbox.categories.primary}</span>
          <span className="rl-body-sm rl-muted">{strings.inbox.alwaysShown}</span>
        </li>
        {OPTIONAL_CATEGORIES.map((category) => {
          const name = strings.inbox.categories[category];
          const shown = !hiddenCategories.includes(category);
          return (
            <li key={category}>
              <label className="rl-toggle rl-body-md">
                <span>{name}</span>
                <span className="rl-toggle__control rl-body-sm rl-muted">
                  <span aria-hidden="true">
                    {shown ? strings.inbox.shown : strings.inbox.hidden}
                  </span>
                  <input
                    type="checkbox"
                    role="switch"
                    aria-label={strings.inbox.showTab(name)}
                    checked={shown}
                    disabled={tabsInactive}
                    onChange={(e) => toggle(category, e.target.checked)}
                  />
                </span>
              </label>
            </li>
          );
        })}
      </ul>

      <h2 className="rl-title-md">{strings.inbox.images}</h2>
      <p className="rl-body-sm rl-muted">{strings.inbox.imagesHelp}</p>
      <ul className="rl-toggles">
        <li>
          <label className="rl-toggle rl-body-md">
            <span>{strings.inbox.loadImagesAutomatically}</span>
            <span className="rl-toggle__control">
              <input
                type="checkbox"
                role="switch"
                aria-label={strings.inbox.loadImagesAutomatically}
                checked={loadRemoteImages}
                onChange={(e) => void save(setLoadImages(e.target.checked))}
              />
            </span>
          </label>
        </li>
      </ul>
    </div>
  );
}
