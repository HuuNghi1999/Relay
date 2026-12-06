import type { ReactNode } from "react";

interface BannerProps {
  tone?: "info" | "error";
  children: ReactNode;
  action?: ReactNode;
}

export function Banner({ tone = "info", children, action }: BannerProps) {
  return (
    <div
      className={`rl-banner ${tone === "error" ? "rl-banner--error" : ""}`}
      role={tone === "error" ? "alert" : "status"}
    >
      <span className="rl-banner__text rl-body-md">{children}</span>
      {action}
    </div>
  );
}
