import { useEffect, useRef } from "react";

/** Controls in which these keys mean something else. */
const TYPING =
  "textarea, select, [contenteditable=true], input:not([type=checkbox]), [role$=dialog]";

const visibleRows = () => [
  ...document.querySelectorAll<HTMLElement>(".rl-main__scroll:not([hidden]) [data-row]"),
];

/**
 * J / K move between rows, X selects and S stars the focused row (Enter opens
 * it, as for any button). Escape clears the selection.
 */
export function useListKeys(enabled: boolean, onEscape: () => void) {
  const escape = useRef(onEscape);
  useEffect(() => {
    escape.current = onEscape;
  });

  useEffect(() => {
    if (!enabled) return;
    const handle = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.target instanceof Element && e.target.closest(TYPING)) return;
      if (e.key === "Escape") {
        escape.current();
        return;
      }
      const key = e.key.toLowerCase();
      const rows = visibleRows();
      const at = rows.findIndex((r) => r.closest("li")?.contains(document.activeElement));
      if (key === "j" || key === "k") {
        const next = at < 0 ? 0 : at + (key === "j" ? 1 : -1);
        rows[Math.max(0, Math.min(next, rows.length - 1))]?.focus();
      } else if (key === "x" || key === "s") {
        const control = key === "x" ? "[data-select]" : "[data-star]";
        rows[at]?.closest("li")?.querySelector<HTMLElement>(control)?.click();
      } else {
        return;
      }
      e.preventDefault();
    };
    window.addEventListener("keydown", handle);
    return () => window.removeEventListener("keydown", handle);
  }, [enabled]);
}
