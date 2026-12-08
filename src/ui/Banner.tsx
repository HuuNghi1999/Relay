import { TriangleAlert } from "lucide-react";
import type { ReactNode } from "react";

interface BannerProps {
  tone?: "info" | "warning" | "error";
  children: ReactNode;
  action?: ReactNode;
}

export function Banner({ tone = "info", children, action }: BannerProps) {
  return (
    <div
      className={`rl-banner ${tone === "info" ? "" : `rl-banner--${tone}`}`}
      role={tone === "error" ? "alert" : "status"}
    >
      {tone === "warning" ? <TriangleAlert size={16} aria-hidden="true" /> : null}
      <span className="rl-banner__text rl-body-md">{children}</span>
      {action}
    </div>
  );
}
