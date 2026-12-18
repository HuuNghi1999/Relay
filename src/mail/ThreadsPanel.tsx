import { Inbox, WifiOff } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { useAccounts } from "../accounts/AccountsProvider";
import { strings } from "../i18n/strings";
import type { MailboxRef, MailThreadSummary } from "../ipc/mail";
import { Banner } from "../ui/Banner";
import { Button } from "../ui/Button";
import { EmptyState, ErrorState, LoadingState } from "../ui/StateView";
import { applyEdits } from "./actions";
import type { RowEdits } from "./actions";
import { ThreadList } from "./ThreadList";
import type { RowControls } from "./ThreadList";
import { useLocalPreview } from "./useLocalPreview";
import { useThreads } from "./useThreads";

/** After this long, say why a list may still be loading. */
const SLOW_LOADING_MS = 6000;

function ListLoading() {
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    const timer = window.setTimeout(() => setSlow(true), SLOW_LOADING_MS);
    return () => window.clearTimeout(timer);
  }, []);
  return (
    <LoadingState
      title={strings.mail.loadingList}
      description={slow ? strings.mail.slowLoading : undefined}
    />
  );
}

interface ThreadsPanelProps {
  accountId: number | null;
  mailbox: MailboxRef;
  /** Hidden panels stay mounted, keeping their list and scroll position. */
  active: boolean;
  /** Changes made since the list was loaded. */
  edits: RowEdits;
  onOpen: (thread: MailThreadSummary) => void;
  controls: RowControls;
  id?: string;
  labelledBy?: string;
}

export function ThreadsPanel({
  accountId,
  mailbox,
  active,
  edits,
  onOpen,
  controls,
  id,
  labelledBy,
}: ThreadsPanelProps) {
  const { accounts, openConnect } = useAccounts();
  const ids =
    accountId === null
      ? accounts.filter((a) => a.includeInAllInboxes).map((a) => a.id)
      : [accountId];
  const { state, refresh, retry, show, loadMore } = useThreads(ids, mailbox);
  const box = useRef<HTMLDivElement>(null);
  const scrollTop = useRef(0);

  // Hiding an element can reset its scroll position.
  useLayoutEffect(() => {
    if (active && box.current) box.current.scrollTop = scrollTop.current;
  }, [active]);

  const emailOf = (of: number) => accounts.find((a) => a.id === of)?.email ?? "";
  const rows = state.status === "ready" ? applyEdits(state.page.threads, edits, mailbox) : [];

  // A Gmail search also looks at what this device kept: shown while Gmail has
  // not answered, and instead of an empty failure when it cannot be reached.
  const kept = useLocalPreview(ids, mailbox.kind === "search" ? mailbox.query : null);
  const settled = state.status === "ready" && state.pending.length + state.late.length === 0;
  const unreachable =
    state.status === "failed" || (settled && rows.length === 0 && state.page.failures.length > 0);
  const keptList = (note: string, action?: ReactNode) => (
    <>
      <Banner action={action}>{note}</Banner>
      <ThreadList
        threads={kept}
        accounts={accounts}
        showAccount={accountId === null}
        onOpen={onOpen}
        {...controls}
      />
    </>
  );

  return (
    <div
      ref={box}
      id={id}
      role={labelledBy ? "tabpanel" : undefined}
      aria-labelledby={labelledBy}
      className="rl-main__scroll"
      hidden={!active}
      onScroll={(e) => {
        if (active) scrollTop.current = e.currentTarget.scrollTop;
      }}
    >
      {mailbox.kind === "spam" ? <Banner tone="warning">{strings.mail.spamNotice}</Banner> : null}

      {state.status === "loading" ? (
        kept.length > 0 ? (
          keptList(strings.search.keptWhileWaiting)
        ) : (
          <ListLoading />
        )
      ) : null}

      {state.status === "failed" && kept.length > 0
        ? keptList(
            strings.search.keptOffline,
            <Button onClick={refresh}>{strings.common.retry}</Button>,
          )
        : null}

      {state.status === "failed" && kept.length === 0 ? (
        <ErrorState
          icon={state.offline ? <WifiOff size={20} /> : undefined}
          title={state.offline ? strings.mail.offline : strings.mail.loadFailed}
          description={state.message}
          action={<Button onClick={refresh}>{strings.common.retry}</Button>}
        />
      ) : null}

      {state.status === "ready" ? (
        <>
          {state.page.failures.map((f) => (
            <Banner
              key={f.accountId}
              tone="error"
              action={
                f.code === "auth_required" ? (
                  <Button onClick={() => openConnect(f.accountId)}>
                    {strings.mail.reauthenticate}
                  </Button>
                ) : (
                  <Button onClick={() => void retry(f.accountId)}>{strings.common.retry}</Button>
                )
              }
            >
              {f.code === "auth_required"
                ? strings.mail.expiredBody(emailOf(f.accountId))
                : f.code === "rate_limited"
                  ? strings.mail.rateLimited(emailOf(f.accountId))
                  : strings.mail.accountFailed(emailOf(f.accountId))}
            </Banner>
          ))}
          {/* One slot per slow account, so the rows below stay put. */}
          {ids.map((slow) => {
            if (state.late.some((l) => l.accountId === slow)) {
              return (
                <Banner
                  key={slow}
                  action={<Button onClick={() => show(slow)}>{strings.mail.showMail}</Button>}
                >
                  {strings.mail.mailArrived(emailOf(slow))}
                </Banner>
              );
            }
            return state.pending.includes(slow) ? (
              <Banner key={slow}>{strings.mail.stillLoading(emailOf(slow))}</Banner>
            ) : null;
          })}
          {rows.length === 0 && unreachable && kept.length > 0
            ? keptList(strings.search.keptOffline)
            : null}
          {rows.length === 0 ? (
            // Never call a mailbox empty while an account is still outstanding.
            state.page.failures.length + state.pending.length + state.late.length === 0 ? (
              <EmptyState
                icon={<Inbox size={20} />}
                title={
                  mailbox.kind === "search" ? strings.search.noResults : strings.mail.emptyMailbox
                }
              />
            ) : null
          ) : (
            <ThreadList
              threads={rows}
              accounts={accounts}
              showAccount={accountId === null}
              onOpen={onOpen}
              {...controls}
            />
          )}
          {state.moreError ? <Banner tone="error">{state.moreError}</Banner> : null}
          {state.page.next.length > 0 ? (
            <div className="rl-more">
              <Button disabled={state.loadingMore} onClick={loadMore}>
                {state.loadingMore ? strings.common.loading : strings.mail.loadMore}
              </Button>
            </div>
          ) : null}
        </>
      ) : null}
    </div>
  );
}
