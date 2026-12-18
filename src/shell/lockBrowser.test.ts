import { afterEach, describe, expect, it } from "vitest";
import { lockBrowser } from "./lockBrowser";

let unlock: (() => void) | undefined;
afterEach(() => {
  unlock?.();
  document.body.innerHTML = "";
});

/** Whether the browser would still do its own thing. */
function allowed(target: Element, event: Event): boolean {
  return target.dispatchEvent(event);
}
const menu = () => new MouseEvent("contextmenu", { bubbles: true, cancelable: true });
const key = (init: KeyboardEventInit) =>
  new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });

describe("lockBrowser", () => {
  it("blocks the page menu but keeps it in fields", () => {
    document.body.innerHTML = `<p>text</p><input /><div contenteditable="true"><b>draft</b></div>`;
    unlock = lockBrowser(document);
    const find = (selector: string) => {
      const found = document.querySelector(selector);
      if (!found) throw new Error(selector);
      return found;
    };
    expect(allowed(find("p"), menu())).toBe(false);
    expect(allowed(find("input"), menu())).toBe(true);
    expect(allowed(find("b"), menu())).toBe(true);
  });

  it("blocks reload, print, save and developer keys", () => {
    unlock = lockBrowser(document);
    for (const init of [
      { key: "F5" },
      { key: "F12" },
      { key: "r", ctrlKey: true },
      { key: "p", ctrlKey: true },
      { key: "s", ctrlKey: true },
      { key: "I", ctrlKey: true, shiftKey: true },
    ]) {
      expect(allowed(document.body, key(init)), JSON.stringify(init)).toBe(false);
    }
  });

  it("leaves editing and the app's own keys alone", () => {
    unlock = lockBrowser(document);
    for (const init of [
      { key: "c", ctrlKey: true },
      { key: "v", ctrlKey: true },
      { key: "a", ctrlKey: true },
      { key: "r" },
      { key: "/" },
      { key: "Enter", ctrlKey: true },
    ]) {
      expect(allowed(document.body, key(init)), JSON.stringify(init)).toBe(true);
    }
  });
});
