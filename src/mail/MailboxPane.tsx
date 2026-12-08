import { Inbox, RefreshCw, WifiOff } from "lucide-react";
import { useState } from "react";
import { useAccounts } from "../accounts/AccountsProvider";
import type { Selection } from "../accounts/selection";
import { strings } from "../i18n/strings";
import type { MailboxRef, MailThreadSummary } from "../ipc/mail";
import { Banner } from "../ui/Banner";
import { Button } from "../ui/Button";
import { IconButton } from "../ui/IconButton";
import { EmptyState, ErrorState, LoadingState } from "../ui/StateView";
import { ThreadList } from "./ThreadList";
import { ThreadReader } from "./ThreadReader";
import { useThreads } from "./useThreads";

interface MailboxPaneProps {
  selection: Selection;
  mailbox: MailboxRef;
  title: string;
}

/** List and reader for one mailbox of one account (or All Inboxes). */
export function MailboxPane({ selection, mailbox, title }: MailboxPaneProps) {
  const { accounts, openConnect } = useAccounts();
  const accountId = selection === "all" ? null : selection;
  const { state, refresh, loadMore } = useThreads(accountId, mailbox);
  const [open, setOpen] = useState<MailThreadSummary | null>(null);

  const emailOf = (id: number) => accounts.find((a) => a.id === id)?.email ?? "";

  if (open) {
    return (
      <div className="rl-main__scroll">
        <ThreadReader
          accountId={open.accountId}
          accountEmail={emailOf(open.accountId)}
          threadId={open.id}
          onBack={() => setOpen(null)}
        />
      </div>
    );
  }

  return (
    <>
      <div className="rl-main__header rl-main__header--spread">
        <h1 className="rl-headline-md" style={{ margin: 0 }}>
          {title}
        </h1>
        <IconButton label={strings.mail.refresh} icon={<RefreshCw size={16} />} onClick={refresh} />
      </div>
      <div className="rl-main__scroll">
        {mailbox.kind === "spam" ? <Banner tone="warning">{strings.mail.spamNotice}</Banner> : null}

        {state.status === "loading" ? <LoadingState title={strings.mail.loadingList} /> : null}

        {state.status === "failed" ? (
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
                    <Button onClick={refresh}>{strings.common.retry}</Button>
                  )
                }
              >
                {f.code === "auth_required"
                  ? strings.mail.expiredBody(emailOf(f.accountId))
                  : strings.mail.accountFailed(emailOf(f.accountId))}
              </Banner>
            ))}
            {state.page.threads.length === 0 ? (
              state.page.failures.length === 0 ? (
                <EmptyState icon={<Inbox size={20} />} title={strings.mail.emptyMailbox} />
              ) : null
            ) : (
              <ThreadList
                threads={state.page.threads}
                accounts={accounts}
                showAccount={selection === "all"}
                onOpen={setOpen}
              />
            )}
            {state.moreError ? <Banner tone="error">{state.moreError}</Banner> : null}
            {state.page.next.length > 0 ? (
              <div className="rl-more">
                <Button disabled={state.loadingMore} onClick={() => void loadMore()}>
                  {state.loadingMore ? strings.common.loading : strings.mail.loadMore}
                </Button>
              </div>
            ) : null}
          </>
        ) : null}
      </div>
    </>
  );
}
