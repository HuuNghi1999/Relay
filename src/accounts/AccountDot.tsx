import { accountColorSlot } from "./color";

/** Decorative identity mark. Always render it next to the account's address. */
export function AccountDot({ accountId }: { accountId: number }) {
  return (
    <span
      className={`rl-account-dot rl-account-dot--${accountColorSlot(accountId)}`}
      aria-hidden="true"
    />
  );
}
