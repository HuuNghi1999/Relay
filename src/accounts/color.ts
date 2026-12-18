/** Number of account colours defined in tokens.css (--rl-account-N). */
export const ACCOUNT_COLOR_COUNT = 6;

/**
 * Colour slot for an account, 1 to ACCOUNT_COLOR_COUNT. Account ids are never
 * reused, so an account keeps its colour for as long as it stays connected.
 */
export function accountColorSlot(accountId: number): number {
  return ((accountId - 1) % ACCOUNT_COLOR_COUNT) + 1;
}
