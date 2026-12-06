/** Numeric count badge (unread counts etc.). Renders nothing for zero or missing counts. */
export function Badge({ count }: { count?: number }) {
  if (!count || count <= 0) return null;
  return <span className="rl-badge">{count}</span>;
}
