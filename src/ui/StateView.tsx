import type { ReactNode } from "react";
import { Spinner } from "./Spinner";

interface StateProps {
  title: string;
  description?: string;
  icon?: ReactNode;
  /** Primary recovery/next action, usually a Button. */
  action?: ReactNode;
}

/** Empty state: nothing to show yet, with an optional next step. */
export function EmptyState({ title, description, icon, action }: StateProps) {
  return (
    <section className="rl-state">
      {icon ? (
        <div className="rl-state__icon" aria-hidden="true">
          {icon}
        </div>
      ) : null}
      <h2 className="rl-title-lg rl-state__title">{title}</h2>
      {description ? <p className="rl-body-md rl-state__body">{description}</p> : null}
      {action ? <div className="rl-state__action">{action}</div> : null}
    </section>
  );
}

/** Error state: announced to assistive tech, always offers a way forward when given one. */
export function ErrorState({ title, description, icon, action }: StateProps) {
  return (
    <section className="rl-state rl-state--error" role="alert">
      {icon ? (
        <div className="rl-state__icon" aria-hidden="true">
          {icon}
        </div>
      ) : null}
      <h2 className="rl-title-lg rl-state__title">{title}</h2>
      {description ? <p className="rl-body-md rl-state__body">{description}</p> : null}
      {action ? <div className="rl-state__action">{action}</div> : null}
    </section>
  );
}

/** Loading state: spinner plus a short status line. */
export function LoadingState({ title, description }: { title: string; description?: string }) {
  return (
    <section className="rl-state">
      <Spinner label={title} />
      <h2 className="rl-title-lg rl-state__title">{title}</h2>
      {description ? <p className="rl-body-md rl-state__body">{description}</p> : null}
    </section>
  );
}
