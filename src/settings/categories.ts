import type { InboxCategory } from "../ipc/settings";

/** Tabs that can be hidden, in display order. Primary always shows. */
export const OPTIONAL_CATEGORIES: readonly InboxCategory[] = [
  "promotions",
  "social",
  "updates",
  "forums",
];

export const visibleCategories = (hidden: readonly InboxCategory[]): InboxCategory[] => [
  "primary",
  ...OPTIONAL_CATEGORIES.filter((c) => !hidden.includes(c)),
];
