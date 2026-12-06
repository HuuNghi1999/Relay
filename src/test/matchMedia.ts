import { vi } from "vitest";

/** Installs a controllable window.matchMedia. Returns a setter that fires change events. */
export function installMatchMedia(initialDark: boolean) {
  let dark = initialDark;
  const listeners = new Set<(e: MediaQueryListEvent) => void>();
  window.matchMedia = vi.fn().mockImplementation((query: string) => ({
    get matches() {
      return query.includes("dark") ? dark : false;
    },
    media: query,
    addEventListener: (_: string, l: (e: MediaQueryListEvent) => void) => listeners.add(l),
    removeEventListener: (_: string, l: (e: MediaQueryListEvent) => void) => listeners.delete(l),
  }));
  return (next: boolean) => {
    dark = next;
    listeners.forEach((l) => l({ matches: next } as MediaQueryListEvent));
  };
}
