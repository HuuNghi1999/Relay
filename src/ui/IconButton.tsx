import type { ButtonHTMLAttributes, ReactNode } from "react";

interface IconButtonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "aria-label"> {
  /** Required: icon-only buttons need an accessible name. */
  label: string;
  icon: ReactNode;
  tone?: "default" | "close";
}

export function IconButton({
  label,
  icon,
  tone = "default",
  type = "button",
  className,
  ...rest
}: IconButtonProps) {
  const classes = ["rl-icon-btn", tone === "close" ? "rl-icon-btn--close" : "", className ?? ""]
    .filter(Boolean)
    .join(" ");
  return (
    <button type={type} aria-label={label} title={label} className={classes} {...rest}>
      {icon}
    </button>
  );
}
