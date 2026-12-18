import { describe, expect, it } from "vitest";
import { foldQuoted } from "./foldQuoted";

const page = (body: string) => new DOMParser().parseFromString(body, "text/html");
const plain = (text: string) => {
  const doc = page('<div style="white-space:pre-wrap"></div>');
  (doc.body.firstElementChild as HTMLElement).textContent = text;
  return doc;
};
const visible = (doc: Document) => {
  const copy = doc.body.cloneNode(true) as HTMLElement;
  copy.querySelectorAll("details").forEach((d) => d.remove());
  return copy.textContent?.trim();
};

describe("foldQuoted", () => {
  it("folds the history at the end of a plain text reply", () => {
    const doc = plain(
      "My answer\r\n\r\nOn Tue, 8 Dec 2026, Someone\r\n<a@example.test> wrote:\r\n> earlier\r\n>\r\n> > older\r\n",
    );
    const details = foldQuoted(doc, "Show quoted text");
    expect(visible(doc)).toBe("My answer");
    expect(details?.open).toBe(false);
    expect(details?.textContent).toContain("On Tue, 8 Dec 2026, Someone");
    expect(details?.textContent).toContain("> > older");
    expect(details?.querySelector("summary")?.getAttribute("aria-label")).toBe("Show quoted text");
  });

  it("leaves answers between quotes, and quote-only messages, in view", () => {
    expect(foldQuoted(plain("> question\nmy answer"), "q")).toBeNull();
    expect(foldQuoted(plain("On Tue, Someone wrote:\n> earlier"), "q")).toBeNull();
    expect(foldQuoted(plain("No quote here"), "q")).toBeNull();
  });

  it("folds Gmail's quote container", () => {
    const doc = page('<div>Thanks</div><div class="gmail_quote">On Tue wrote:<p>earlier</p></div>');
    expect(foldQuoted(doc, "q")).not.toBeNull();
    expect(visible(doc)).toBe("Thanks");
    expect(doc.body.textContent).toContain("earlier");
  });

  it("never folds a forwarded message or a quote that text follows", () => {
    const forwarded = page(
      '<div>FYI</div><div class="gmail_quote">---------- Forwarded message ---------<p>x</p></div>',
    );
    expect(foldQuoted(forwarded, "q")).toBeNull();
    const followed = page('<div>a</div><blockquote type="cite">b</blockquote><div>c</div>');
    expect(foldQuoted(followed, "q")).toBeNull();
  });
});
