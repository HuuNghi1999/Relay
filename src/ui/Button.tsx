import type { ComponentPropsWithRef, ReactNode } from "react";
import { Kbd } from "./Kbd";

export type ButtonVariant = "primary" | "secondary" | "ghost" | "danger";

interface ButtonProps extends ComponentPropsWithRef<"button"> {
  variant?: ButtonVariant;
  icon?: ReactNode;
  /** Optional keyboard hint shown on the right, e.g. "C". */
  shortcut?: string;
  block?: boolean;
}

export function Button({
  variant = "secondary",
  icon,
  shortcut,
  block = false,
  type = "button",
  className,
  children,
  ...rest
}: ButtonProps) {
  const classes = ["rl-btn", `rl-btn--${variant}`, block ? "rl-btn--block" : "", className ?? ""]
    .filter(Boolean)
    .join(" ");
  return (
    <button type={type} className={classes} aria-keyshortcuts={shortcut} {...rest}>
      {icon}
      <span>{children}</span>
      {shortcut ? (
        <>
          <span className="rl-btn__spacer" />
          <Kbd>{shortcut}</Kbd>
        </>
      ) : null}
    </button>
  );
}
