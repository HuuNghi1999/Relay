import { KeyRound, MailX, Search } from "lucide-react";
import { useAccounts } from "../accounts/AccountsProvider";
import type { Selection } from "../accounts/selection";
import { strings } from "../i18n/strings";
import { Banner } from "../ui/Banner";
import { Button } from "../ui/Button";
import { EmptyState, ErrorState, LoadingState } from "../ui/StateView";
import { TextInput } from "../ui/TextInput";
import { mailboxLabel } from "./navigation";
import type { MailboxId } from "./navigation";

/**
 * Mail area for a mailbox. Mail is not synced until M3, so the content is only
 * ever a truthful account state; there is deliberately no sample mail here.
 */
export function MailView({ mailbox, selection }: { mailbox: MailboxId; selection: Selection }) {
  const { phase, accounts, signInAvailable, openConnect, reload } = useAccounts();
  const current = accounts.find((a) => a.id === selection) ?? null;
  const expired = accounts.find((a) => a.status === "auth_required") ?? null;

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
    return (
      <>
        {current === null && expired ? (
          <Banner
            action={
              <Button onClick={() => openConnect(expired.id)}>{strings.mail.reauthenticate}</Button>
            }
          >
            {strings.mail.expiredBody(expired.email)}
          </Banner>
        ) : null}
        <EmptyState
          icon={<MailX size={20} />}
          title={strings.mail.notSyncedTitle}
          description={strings.mail.notSyncedBody}
        />
      </>
    );
  }

  return (
    <section className="rl-main" aria-label={mailboxLabel(mailbox)}>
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
      <div className="rl-main__header">
        <h1 className="rl-headline-md" style={{ margin: 0 }}>
          {mailboxLabel(mailbox)}
        </h1>
      </div>
      <div className="rl-main__body">{content()}</div>
    </section>
  );
}
