export function Spinner({ label }: { label: string }) {
  return <div className="rl-spinner" role="status" aria-label={label} />;
}
