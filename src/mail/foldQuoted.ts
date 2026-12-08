/**
 * Folds the quoted history at the end of a message behind "•••", using a
 * native `<details>` so it works in a frame where scripts cannot run. Only
 * history that nothing follows is folded: answers written between quotes, and
 * forwarded messages, stay in view.
 */
export function foldQuoted(doc: Document, label: string): HTMLDetailsElement | null {
  return foldHtml(doc, label) ?? foldPlainText(doc, label);
}

function folded(doc: Document, label: string): HTMLDetailsElement {
  const details = doc.createElement("details");
  details.className = "rl-quote";
  const summary = doc.createElement("summary");
  summary.textContent = "•••";
  summary.title = label;
  summary.setAttribute("aria-label", label);
  details.append(summary);
  return details;
}

/** The containers Gmail and Apple Mail put quoted history in. */
function foldHtml(doc: Document, label: string): HTMLDetailsElement | null {
  const quote = doc.body.querySelector(
    ".gmail_quote_container, .gmail_quote, blockquote[type=cite]",
  );
  if (!quote || /forwarded message/i.test(quote.textContent ?? "")) return null;

  const around = doc.createRange();
  around.setStart(doc.body, 0);
  around.setEndBefore(quote);
  if (around.toString().trim() === "") return null;
  around.selectNodeContents(doc.body);
  around.setStartAfter(quote);
  if (around.toString().trim() !== "") return null;

  const details = folded(doc, label);
  quote.replaceWith(details);
  details.append(quote);
  return details;
}

/** Where the trailing ">" lines and the "… wrote:" above them begin. */
function quoteStart(lines: readonly string[]): number | null {
  const blank = (i: number) => lines[i]?.trim() === "";
  const quoted = (i: number) => lines[i]?.startsWith(">") === true;

  let start = lines.length;
  while (start > 0 && (blank(start - 1) || quoted(start - 1))) start--;
  while (start < lines.length && blank(start)) start++;
  if (start === lines.length) return null;

  let intro = start;
  while (intro > 0 && blank(intro - 1)) intro--;
  if (intro > 0 && lines[intro - 1]?.trim().endsWith(":")) {
    // The introduction may be wrapped onto a few lines.
    const end = intro;
    while (intro > 0 && !blank(intro - 1) && end - intro < 3) intro--;
    start = intro;
  }
  return start;
}

/** Plain text mail arrives from Rust as one `pre-wrap` block. */
function foldPlainText(doc: Document, label: string): HTMLDetailsElement | null {
  const block = doc.body.firstElementChild as HTMLElement | null;
  if (!block || doc.body.childNodes.length !== 1 || block.style.whiteSpace !== "pre-wrap") {
    return null;
  }
  if (block.childNodes.length !== 1 || block.firstChild?.nodeType !== 3) return null;

  const lines = (block.textContent ?? "").split("\n");
  const start = quoteStart(lines);
  if (start === null) return null;
  const written = lines.slice(0, start).join("\n").trimEnd();
  // A message that is nothing but a quote is shown as it is.
  if (written === "") return null;

  const details = folded(doc, label);
  details.append(doc.createTextNode(lines.slice(start).join("\n")));
  block.replaceChildren(doc.createTextNode(written), details);
  return details;
}
