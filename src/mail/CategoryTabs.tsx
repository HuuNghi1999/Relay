import type { KeyboardEvent } from "react";
import { strings } from "../i18n/strings";
import type { MailCategoryCount } from "../ipc/mail";
import type { InboxCategory } from "../ipc/settings";

interface CategoryTabsProps {
  categories: InboxCategory[];
  active: InboxCategory;
  counts: MailCategoryCount[];
  onSelect: (category: InboxCategory) => void;
}

export const tabId = (category: InboxCategory) => `rl-tab-${category}`;
export const panelId = (category: InboxCategory) => `rl-tabpanel-${category}`;

/** Left and Right move between tabs; Enter or Space selects (native buttons). */
export function CategoryTabs({ categories, active, counts, onSelect }: CategoryTabsProps) {
  function move(event: KeyboardEvent<HTMLDivElement>) {
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    const tabs = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('[role="tab"]')];
    const at = tabs.indexOf(document.activeElement as HTMLButtonElement);
    if (at < 0) return;
    event.preventDefault();
    tabs[(at + step + tabs.length) % tabs.length]?.focus();
  }

  return (
    <div className="rl-tabs" role="tablist" aria-label={strings.inbox.tabs} onKeyDown={move}>
      {categories.map((category) => {
        const count = counts.find((c) => c.category === category);
        const shown =
          count && count.unread > 0
            ? count.more || count.unread > 99
              ? "99+"
              : String(count.unread)
            : null;
        return (
          <button
            key={category}
            id={tabId(category)}
            type="button"
            role="tab"
            className="rl-tab rl-body-md"
            aria-selected={category === active}
            aria-controls={category === active ? panelId(category) : undefined}
            tabIndex={category === active ? 0 : -1}
            onClick={() => onSelect(category)}
          >
            {strings.inbox.categories[category]}
            {shown ? (
              <>
                <span className="rl-tab__count" aria-hidden="true">
                  {shown}
                </span>
                <span className="rl-visually-hidden">{strings.inbox.unreadCount(shown)}</span>
              </>
            ) : null}
          </button>
        );
      })}
    </div>
  );
}
