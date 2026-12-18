import { Search, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { FormEvent, KeyboardEvent } from "react";
import { strings } from "../i18n/strings";
import { Button } from "../ui/Button";
import { TextInput } from "../ui/TextInput";

interface SearchBarProps {
  /** A search is showing its results. */
  active: boolean;
  disabled: boolean;
  /** The whole query, as Gmail will read it. */
  onSearch: (query: string) => void;
  onClear: () => void;
}

const FILTERS = [
  { id: "unread", operator: "is:unread" },
  { id: "attachment", operator: "has:attachment" },
] as const;
type FilterId = (typeof FILTERS)[number]["id"];

const TYPING = "input, textarea, select, [contenteditable=true]";

/** What the user typed plus the filters switched on, as one Gmail query. */
export function buildQuery(text: string, on: readonly FilterId[]): string {
  const operators = FILTERS.filter((f) => on.includes(f.id)).map((f) => f.operator);
  return [text.trim(), ...operators].filter(Boolean).join(" ");
}

export function SearchBar({ active, disabled, onSearch, onClear }: SearchBarProps) {
  const [text, setText] = useState("");
  const [filters, setFilters] = useState<readonly FilterId[]>([]);
  const input = useRef<HTMLInputElement>(null);
  const query = buildQuery(text, filters);

  // The search ended some other way (another mailbox was chosen): start fresh.
  const wasActive = useRef(active);
  useEffect(() => {
    if (wasActive.current && !active) {
      setText("");
      setFilters([]);
    }
    wasActive.current = active;
  }, [active]);

  // "/" jumps to the box, unless something is already being typed in.
  useEffect(() => {
    const handle = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "/" || e.ctrlKey || e.metaKey || e.altKey || e.defaultPrevented) return;
      if (e.target instanceof Element && e.target.closest(TYPING)) return;
      e.preventDefault();
      input.current?.focus();
    };
    window.addEventListener("keydown", handle);
    return () => window.removeEventListener("keydown", handle);
  }, []);

  function submit(e?: FormEvent) {
    e?.preventDefault();
    if (query !== "" && !disabled) onSearch(query);
  }

  function clear() {
    setText("");
    setFilters([]);
    onClear();
    input.current?.focus();
  }

  function toggle(id: FilterId) {
    const next = filters.includes(id) ? filters.filter((f) => f !== id) : [...filters, id];
    setFilters(next);
    // Changing a filter while results show updates them.
    const changed = buildQuery(text, next);
    if (active && changed !== "") onSearch(changed);
  }

  function onKeyDown(e: KeyboardEvent<HTMLInputElement>) {
    if (e.key === "Escape" && (active || text !== "")) {
      e.preventDefault();
      clear();
    }
  }

  return (
    <form className="rl-search" role="search" onSubmit={submit}>
      <TextInput
        ref={input}
        label={strings.search.label}
        placeholder={strings.mail.searchPlaceholder}
        leadingIcon={<Search size={16} aria-hidden="true" />}
        shortcut="/"
        disabled={disabled}
        title={disabled ? strings.mail.searchDisabled : undefined}
        value={text}
        maxLength={500}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={onKeyDown}
      />
      <div className="rl-search__filters" role="group" aria-label={strings.search.filters}>
        {FILTERS.map((f) => (
          <button
            key={f.id}
            type="button"
            className="rl-chip rl-chip--button"
            aria-pressed={filters.includes(f.id)}
            disabled={disabled}
            onClick={() => toggle(f.id)}
          >
            {strings.search[f.id]}
          </button>
        ))}
      </div>
      <Button type="submit" variant="primary" disabled={disabled || query === ""}>
        {strings.search.search}
      </Button>
      {active || text !== "" || filters.length > 0 ? (
        <Button type="button" variant="ghost" icon={<X size={16} />} onClick={clear}>
          {strings.search.clear}
        </Button>
      ) : null}
    </form>
  );
}
