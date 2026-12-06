export type PillTone = "neutral" | "synced" | "warning" | "error";

export function StatusPill({ tone = "neutral", label }: { tone?: PillTone; label: string }) {
  return (
    <span className={`rl-pill rl-pill--${tone}`} role="status">
      <span className="rl-pill__dot" aria-hidden="true" />
      {label}
    </span>
  );
}
