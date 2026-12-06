import type { InputHTMLAttributes, ReactNode } from "react";
import { Kbd } from "./Kbd";

interface TextInputProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "aria-label"> {
  /** Required accessible name (the placeholder is not a label). */
  label: string;
  leadingIcon?: ReactNode;
  shortcut?: string;
}

export function TextInput({
  label,
  leadingIcon,
  shortcut,
  disabled,
  className,
  ...rest
}: TextInputProps) {
  const classes = ["rl-input", disabled ? "rl-input--disabled" : "", className ?? ""]
    .filter(Boolean)
    .join(" ");
  return (
    <div className={classes}>
      {leadingIcon}
      <input
        className="rl-input__field"
        aria-label={label}
        aria-keyshortcuts={shortcut}
        disabled={disabled}
        {...rest}
      />
      {shortcut ? <Kbd>{shortcut}</Kbd> : null}
    </div>
  );
}
