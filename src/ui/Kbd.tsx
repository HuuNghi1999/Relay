import type { ReactNode } from "react";

export function Kbd({ children }: { children: ReactNode }) {
  // Decorative hint: the real shortcut is exposed through aria-keyshortcuts on the control.
  return (
    <kbd className="rl-kbd" aria-hidden="true">
      {children}
    </kbd>
  );
}
