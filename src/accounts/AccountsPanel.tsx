import { useState } from "react";
import { strings } from "../i18n/strings";
import type { AccountSummary } from "../ipc/accounts";
import { IpcError } from "../ipc/client";
import { Avatar } from "../ui/Avatar";
import { Banner } from "../ui/Banner";
import { Button } from "../ui/Button";
import { ConfirmDialog } from "../ui/ConfirmDialog";
import { EmptyState, ErrorState, LoadingState } from "../ui/StateView";
import { StatusPill } from "../ui/StatusPill";
import { AccountDot } from "./AccountDot";
import { useAccounts } from "./AccountsProvider";

/** Settings → Accounts. */
export function AccountsPanel() {
  const {
    phase,
    accounts,
    reload,
    openConnect,
    remove,
    setDefaultSender,
    setIncludeInAll,
    verify,
  } = useAccounts();
  const [removing, setRemoving] = useState<AccountSummary | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);

  async function attempt(action: () => Promise<void>) {
    setFailure(null);
    try {
      await action();
    } catch (e) {
      setFailure(e instanceof IpcError ? e.message : strings.accounts.actionFailed);
    }
  }

  async function confirmRemove(account: AccountSummary) {
    setRemoving(null);
    setNotice(null);
    await attempt(async () => {
      const result = await remove(account.id);
      if (!result.revokedAtGoogle) setNotice(strings.accounts.revokeFailed(account.email));
    });
  }

  if (phase === "loading") return <LoadingState title={strings.common.loading} />;
  if (phase === "failed") {
    return (
      <ErrorState
        title={strings.accounts.loadFailed}
        action={<Button onClick={() => void reload()}>{strings.common.retry}</Button>}
      />
    );
  }

  return (
    <div className="rl-settings__panel">
      <h1 className="rl-headline-lg">{strings.accounts.heading}</h1>
      <p className="rl-body-md rl-muted">{strings.accounts.intro}</p>

      <div className="rl-row">
        <Button variant="primary" onClick={() => openConnect(null)}>
          {strings.accounts.add}
        </Button>
        {accounts.length > 0 ? (
          <Button onClick={() => void attempt(verify)}>{strings.accounts.check}</Button>
        ) : null}
      </div>

      {failure ? <Banner tone="error">{failure}</Banner> : null}
      {notice ? <Banner tone="error">{notice}</Banner> : null}

      {accounts.length === 0 ? (
        <EmptyState title={strings.mail.emptyNoAccountTitle} />
      ) : (
        <ul className="rl-accounts">
          {accounts.map((account) => {
            const name = account.displayName ?? account.email;
            const expired = account.status === "auth_required";
            return (
              <li key={account.id} className="rl-accounts__item" aria-label={account.email}>
                <Avatar name={name} />
                <div className="rl-accounts__text">
                  <span className="rl-title-md">{name}</span>
                  {account.isDefaultSender ? (
                    <span className="rl-label-md rl-muted">{strings.accounts.defaultSender}</span>
                  ) : null}
                  <span className="rl-account-label rl-body-sm rl-muted">
                    <AccountDot accountId={account.id} />
                    {account.email}
                  </span>
                  <label className="rl-body-sm">
                    <input
                      type="checkbox"
                      checked={account.includeInAllInboxes}
                      onChange={(e) => {
                        const include = e.target.checked;
                        void attempt(() => setIncludeInAll(account.id, include));
                      }}
                    />{" "}
                    {strings.accounts.includeInAll}
                  </label>
                </div>
                <StatusPill
                  tone={expired ? "warning" : "synced"}
                  label={expired ? strings.accounts.expired : strings.accounts.connected}
                />
                <div className="rl-row">
                  {expired ? (
                    <Button variant="primary" onClick={() => openConnect(account.id)}>
                      {strings.accounts.reconnect}
                    </Button>
                  ) : null}
                  {account.isDefaultSender ? null : (
                    <Button onClick={() => void attempt(() => setDefaultSender(account.id))}>
                      {strings.accounts.setDefault}
                    </Button>
                  )}
                  <Button variant="ghost" onClick={() => setRemoving(account)}>
                    {strings.accounts.remove}
                  </Button>
                </div>
              </li>
            );
          })}
        </ul>
      )}

      <p className="rl-body-sm rl-muted">{strings.accounts.isolation}</p>

      <ConfirmDialog
        open={removing !== null}
        destructive
        title={strings.accounts.removeTitle}
        description={removing ? strings.accounts.removeBody(removing.email) : ""}
        confirmLabel={strings.accounts.remove}
        onCancel={() => setRemoving(null)}
        onConfirm={() => {
          if (removing) void confirmRemove(removing);
        }}
      />
    </div>
  );
}
