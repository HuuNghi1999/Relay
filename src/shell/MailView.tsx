import { MailX, Search } from "lucide-react";
import { strings } from "../i18n/strings";
import { Button } from "../ui/Button";
import { EmptyState } from "../ui/StateView";
import { TextInput } from "../ui/TextInput";
import { mailboxLabel } from "./navigation";
import type { MailboxId } from "./navigation";

/**
 * Mail area for a mailbox. Until accounts exist (M2) and mail is synced (M3)
 * the only truthful content is the "no account connected" state; there is
 * deliberately no sample mail here.
 */
export function MailView({ mailbox }: { mailbox: MailboxId }) {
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
      <div className="rl-main__body">
        <EmptyState
          icon={<MailX size={20} />}
          title={strings.mail.emptyNoAccountTitle}
          description={strings.mail.emptyNoAccountBody}
          action={
            <Button variant="primary" disabled>
              {strings.mail.connectAccount}
            </Button>
          }
        />
      </div>
    </section>
  );
}
