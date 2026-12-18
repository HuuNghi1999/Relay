/**
 * Takes away what belongs to a web browser and not to a desktop app: the page's
 * context menu (Back, Reload, Save as, Print) and the keys that do the same.
 * Release builds only, so development keeps its tools. DevTools themselves are
 * not part of a release build at all.
 */

/** Fields keep their menu, for cut, copy, paste and spelling. */
function editable(target: EventTarget | null): boolean {
  // Not `instanceof`: a node from the message frame belongs to another realm.
  const element = target as Element | null;
  return Boolean(
    element?.closest?.("input, textarea, [contenteditable]:not([contenteditable=false])"),
  );
}

/** Reload, print, save, view source and developer tools. */
function browserKey(e: KeyboardEvent): boolean {
  const key = e.key.toLowerCase();
  if (key === "f5" || key === "f12") return true;
  if (!e.ctrlKey && !e.metaKey) return false;
  if (e.shiftKey) return ["r", "i", "j", "c"].includes(key);
  return ["r", "p", "s", "u"].includes(key);
}

export function lockBrowser(doc: Document): () => void {
  const onMenu = (e: Event) => {
    if (!editable(e.target)) e.preventDefault();
  };
  // Only the browser's own action is stopped; the app still sees the key.
  const onKey = (e: KeyboardEvent) => {
    if (browserKey(e)) e.preventDefault();
  };
  doc.addEventListener("contextmenu", onMenu);
  doc.addEventListener("keydown", onKey, true);
  return () => {
    doc.removeEventListener("contextmenu", onMenu);
    doc.removeEventListener("keydown", onKey, true);
  };
}
