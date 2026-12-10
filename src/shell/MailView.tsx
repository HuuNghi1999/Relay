import { KeyRound, MailX, Search } from "lucide-react";
import { useAccounts } from "../accounts/AccountsProvider";
import type { Selection } from "../accounts/selection";
import { strings } from "../i18n/strings";
import type { MailboxRef } from "../ipc/mail";
import { MailboxPane } from "../mail/MailboxPane";
import { Button } from "../ui/Button";
import { EmptyState, ErrorState, LoadingState } from "../ui/StateView";
import { TextInput } from "../ui/TextInput";

/** Mail area: account states that block reading, otherwise the mailbox. */
interface MailViewProps {
  mailbox: MailboxRef;
  title: string;
  selection: Selection;
  /** Changes when the mailbox is chosen again: the open message closes. */
  reset: number;
  onMailChanged: () => void;
}

export function MailView({ mailbox, title, selection, reset, onMailChanged }: MailViewProps) {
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
        <TextInput
          label={strings.mail.searchPlaceholder}
          placeholder={strings.mail.searchPlaceholder}
          leadingIcon={<Search size={16} aria-hidden="true" />}
          shortcut="/"
          disabled
          title={strings.mail.searchDisabled}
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
          onMailChanged={onMailChanged}
        />
      )}
    </section>
  );
}
