import { KeyRound, MailX } from "lucide-react";
import { useAccounts } from "../accounts/AccountsProvider";
import type { Selection } from "../accounts/selection";
import { strings } from "../i18n/strings";
import type { MailboxRef } from "../ipc/mail";
import { MailboxPane } from "../mail/MailboxPane";
import { SearchBar } from "../mail/SearchBar";
import { Button } from "../ui/Button";
import { EmptyState, ErrorState, LoadingState } from "../ui/StateView";

/** Mail area: account states that block reading, otherwise the mailbox. */
interface MailViewProps {
  mailbox: MailboxRef;
  title: string;
  selection: Selection;
  /** Changes when the mailbox is chosen again: the open message closes. */
  reset: number;
  /** A conversation to open as soon as the list is there. */
  openRequest: { accountId: number; threadId: string; nonce: number } | null;
  onOpenHandled: () => void;
  /** The query whose results are showing, if any. */
  search: string | null;
  onSearch: (query: string) => void;
  onClearSearch: () => void;
  onMailChanged: () => void;
}

export function MailView({
  mailbox,
  title,
  selection,
  reset,
  openRequest,
  onOpenHandled,
  search,
  onSearch,
  onClearSearch,
  onMailChanged,
}: MailViewProps) {
  const { phase, accounts, signInAvailable, openConnect, reload } = useAccounts();
  const current = accounts.find((a) => a.id === selection) ?? null;

  function content() {
    if (phase === "loading") return <LoadingState title={strings.common.loading} />;
    if (phase === "failed") {
      return (
        <ErrorState
          title={strings.accounts.loadFailed}
          action={<Button onClick={() => void reload()}>{strings.common.retry}</Button>}
        />
      );
    }
    if (accounts.length === 0) {
      return (
        <EmptyState
          icon={<MailX size={20} />}
          title={strings.mail.emptyNoAccountTitle}
          description={
            signInAvailable ? strings.mail.emptyNoAccountBody : strings.connect.notConfigured
          }
          action={
            <Button variant="primary" disabled={!signInAvailable} onClick={() => openConnect(null)}>
              {strings.mail.connectAccount}
            </Button>
          }
        />
      );
    }
    if (current?.status === "auth_required") {
      return (
        <ErrorState
          icon={<KeyRound size={20} />}
          title={strings.mail.expiredTitle}
          description={strings.mail.expiredBody(current.email)}
          action={
            <Button variant="primary" onClick={() => openConnect(current.id)}>
              {strings.mail.reauthenticate}
            </Button>
          }
        />
      );
    }
    return null;
  }

  const blocked = content();

  return (
    <section className="rl-main" aria-label={title}>
      <div className="rl-main__bar">
        <SearchBar
          active={search !== null}
          disabled={blocked !== null}
          onSearch={onSearch}
          onClear={onClearSearch}
        />
      </div>
      {blocked ? (
        <>
          <div className="rl-main__header">
            <h1 className="rl-headline-md" style={{ margin: 0 }}>
              {title}
            </h1>
          </div>
          <div className="rl-main__body">{blocked}</div>
        </>
      ) : (
        <MailboxPane
          key={`${selection}:${JSON.stringify(mailbox)}:${reset}`}
          selection={selection}
          mailbox={mailbox}
          title={title}
          openRequest={openRequest}
          onOpenHandled={onOpenHandled}
          onMailChanged={onMailChanged}
        />
      )}
    </section>
  );
}
