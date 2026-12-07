import { useEffect, useId, useRef } from "react";
import { strings } from "../i18n/strings";
import { Banner } from "../ui/Banner";
import { Button } from "../ui/Button";
import { Spinner } from "../ui/Spinner";
import { useAccounts } from "./AccountsProvider";

/**
 * Explains the permissions before the browser opens (SECURITY.md §2), then
 * shows the waiting and failure states of the sign-in.
 */
export function ConnectDialog() {
  const { flow, startSignIn, closeConnect, accounts, signInAvailable } = useAccounts();
  const titleId = useId();
  const dialogRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (flow.kind !== "closed") dialogRef.current?.focus();
  }, [flow.kind]);

  if (flow.kind === "closed") return null;

  const target = accounts.find((a) => a.id === flow.reconnectId);
  const title = target ? strings.connect.reconnectTitle : strings.connect.title;

  return (
    <div
      className="rl-overlay"
      onKeyDown={(e) => {
        if (e.key === "Escape") closeConnect();
      }}
    >
      <div
        ref={dialogRef}
        tabIndex={-1}
        className="rl-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
      >
        <h2 id={titleId} className="rl-headline-md rl-dialog__title">
          {title}
        </h2>

        {flow.kind === "waiting" ? (
          <div className="rl-state">
            <Spinner label={strings.common.loading} />
            <p className="rl-body-md rl-state__body">{strings.connect.waiting}</p>
          </div>
        ) : (
          <>
            <p className="rl-body-md rl-dialog__body">
              {target ? strings.connect.reconnectBody(target.email) : strings.connect.body}
            </p>
            <ul className="rl-body-md">
              {strings.connect.permissions.map((p) => (
                <li key={p}>{p}</li>
              ))}
            </ul>
            <p className="rl-body-sm rl-muted">{strings.connect.storage}</p>
            {flow.kind === "failed" ? <Banner tone="error">{flow.message}</Banner> : null}
            {signInAvailable ? null : <Banner tone="error">{strings.connect.notConfigured}</Banner>}
          </>
        )}

        <div className="rl-dialog__actions">
          <Button onClick={closeConnect}>{strings.common.cancel}</Button>
          {flow.kind === "waiting" ? null : (
            <Button
              variant="primary"
              disabled={!signInAvailable}
              onClick={() => void startSignIn()}
            >
              {flow.kind === "failed" ? strings.common.retry : strings.connect.continue}
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
