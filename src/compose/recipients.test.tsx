import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { RecipientField } from "./RecipientField";
import { accept, suggest, tokenStart } from "./recipients";

const nghi = { name: "Nghị Nguyễn", email: "nghi@example.test" };
const sam = { name: "Lee, Sam", email: "sam@example.test" };
const nga = { name: "", email: "nga@example.test" };
const contacts = [nghi, sam, nga];
const emails = (field: string) => suggest(contacts, field).map((c) => c.email);

describe("recipient suggestions", () => {
  it("matches the start of a name word or the address, ignoring accents", () => {
    expect(emails("ng")).toEqual(["nghi@example.test", "nga@example.test"]);
    expect(emails("nguyen")).toEqual(["nghi@example.test"]);
    expect(emails("sam@")).toEqual(["sam@example.test"]);
    expect(emails("example")).toEqual([]);
    expect(emails("")).toEqual([]);
  });

  it("looks only at the address being typed and does not repeat one", () => {
    expect(emails("nghi@example.test, ng")).toEqual(["nga@example.test"]);
    expect(tokenStart('"Lee, Sam" <sam@example.test>')).toBe(0);
  });

  it("replaces what was typed and quotes a name with a comma", () => {
    expect(accept("a@x.test;ng", nghi)).toBe("a@x.test; Nghị Nguyễn <nghi@example.test>, ");
    expect(accept("sa", sam)).toBe('"Lee, Sam" <sam@example.test>, ');
    expect(accept("nga", nga)).toBe("nga@example.test, ");
  });

  it("is chosen with the arrows and Enter, and closed with Escape", async () => {
    function Field() {
      const [value, setValue] = useState("");
      return <RecipientField label="To" value={value} contacts={contacts} onChange={setValue} />;
    }
    render(<Field />);
    const input = screen.getByRole("combobox", { name: "To" });
    await userEvent.type(input, "ng");
    expect(screen.getAllByRole("option")).toHaveLength(2);
    await userEvent.keyboard("{ArrowDown}{Enter}");
    expect(input).toHaveValue("nga@example.test, ");
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    await userEvent.type(input, "sa");
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });
});
