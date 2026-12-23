import { useId, useState } from "react";
import type { KeyboardEvent, Ref } from "react";
import { strings } from "../i18n/strings";
import type { MailContact } from "../ipc/mail";
import { accept, suggest } from "./recipients";

interface RecipientFieldProps {
  label: string;
  value: string;
  contacts: readonly MailContact[];
  inputRef?: Ref<HTMLInputElement>;
  onChange: (value: string) => void;
}

/** A recipient input that offers people from the account's mail. */
export function RecipientField({
  label,
  value,
  contacts,
  inputRef,
  onChange,
}: RecipientFieldProps) {
  const listId = useId();
  // Closed until something is typed, so a filled-in reply does not open it.
  const [open, setOpen] = useState(false);
  const [chosen, setChosen] = useState(0);
  const found = open ? suggest(contacts, value) : [];
  const shown = found.length > 0;
  const active = Math.min(chosen, found.length - 1);

  function pick(contact: MailContact) {
    onChange(accept(value, contact));
    setOpen(false);
  }

  function onKeyDown(e: KeyboardEvent) {
    const contact = found[active];
    // Ctrl+Enter still sends.
    if (!contact || e.ctrlKey || e.metaKey) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const step = e.key === "ArrowDown" ? 1 : -1;
      setChosen((active + step + found.length) % found.length);
    } else if (e.key === "Enter" || (e.key === "Tab" && !e.shiftKey)) {
      pick(contact);
    } else if (e.key === "Escape") {
      setOpen(false);
    } else {
      return;
    }
    e.preventDefault();
    e.stopPropagation();
  }

  return (
    <div className="rl-compose__field rl-recipient">
      <label className="rl-body-sm rl-muted" htmlFor={`${listId}-input`}>
        {label}
      </label>
      <input
        id={`${listId}-input`}
        ref={inputRef}
        role="combobox"
        aria-autocomplete="list"
        aria-expanded={shown}
        aria-controls={shown ? listId : undefined}
        aria-activedescendant={shown ? `${listId}-${active}` : undefined}
        autoComplete="off"
        value={value}
        onChange={(e) => {
          setOpen(true);
          setChosen(0);
          onChange(e.target.value);
        }}
        onKeyDown={onKeyDown}
        onBlur={() => setOpen(false)}
      />
      {shown ? (
        <ul
          id={listId}
          className="rl-recipient__list"
          role="listbox"
          aria-label={strings.compose.suggestions}
        >
          {found.map((contact, i) => (
            <li
              key={contact.email}
              id={`${listId}-${i}`}
              role="option"
              aria-selected={i === active}
              className="rl-recipient__option"
              // Before the input loses focus and closes the list.
              onMouseDown={(e) => {
                e.preventDefault();
                pick(contact);
              }}
              onMouseEnter={() => setChosen(i)}
            >
              <span className="rl-body-md">{contact.name || contact.email}</span>
              {contact.name ? <span className="rl-body-sm rl-muted">{contact.email}</span> : null}
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}
