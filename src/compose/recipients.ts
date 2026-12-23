import type { MailContact } from "../ipc/mail";

/** Most suggestions shown at once. */
export const MAX_SUGGESTIONS = 6;

/** Where the address being typed starts: after the last separator outside quotes and brackets. */
export function tokenStart(field: string): number {
  let quoted = false;
  let angled = false;
  let start = 0;
  for (let i = 0; i < field.length; i++) {
    const c = field[i];
    if (c === '"') quoted = !quoted;
    else if (!quoted && c === "<") angled = true;
    else if (!quoted && c === ">") angled = false;
    else if (!quoted && !angled && (c === "," || c === ";")) start = i + 1;
  }
  return start;
}

/** Lower case without accents, so "nghi" finds "Nghị". */
const plain = (text: string) =>
  text.normalize("NFD").replace(/\p{M}/gu, "").replace(/đ/gi, "d").toLowerCase();

/**
 * Contacts whose name words or address start with what is being typed, in the
 * order given. Addresses already in the field are not offered again.
 */
export function suggest(contacts: readonly MailContact[], field: string): MailContact[] {
  const start = tokenStart(field);
  const typed = plain(field.slice(start).trim());
  if (typed === "") return [];
  const taken = field.slice(0, start).toLowerCase();
  return contacts
    .filter((c) => {
      const email = c.email.toLowerCase();
      if (taken.includes(email)) return false;
      const name = plain(c.name);
      return (
        email.startsWith(typed) ||
        name.startsWith(typed) ||
        name.split(/\s+/).some((word) => word.startsWith(typed))
      );
    })
    .slice(0, MAX_SUGGESTIONS);
}

/** A contact as it goes into a field. Names that would confuse the parser are quoted. */
function typedForm({ name, email }: MailContact): string {
  const clean = name.replace(/["<>\p{Cc}]/gu, "").trim();
  if (clean === "") return email;
  return /[,;@]/.test(clean) ? `"${clean}" <${email}>` : `${clean} <${email}>`;
}

/** The field with what was being typed replaced, ready for the next address. */
export function accept(field: string, contact: MailContact): string {
  const before = field.slice(0, tokenStart(field)).trimEnd();
  return `${before}${before ? " " : ""}${typedForm(contact)}, `;
}
