import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Avatar, initialsOf } from "./Avatar";
import { Badge } from "./Badge";
import { Banner } from "./Banner";
import { Button } from "./Button";
import { IconButton } from "./IconButton";
import { EmptyState, ErrorState, LoadingState } from "./StateView";
import { TextInput } from "./TextInput";

describe("Button", () => {
  it("fires onClick, and not when disabled", async () => {
    const onClick = vi.fn();
    const { rerender } = render(<Button onClick={onClick}>Archive</Button>);
    await userEvent.click(screen.getByRole("button", { name: "Archive" }));
    expect(onClick).toHaveBeenCalledTimes(1);

    rerender(
      <Button onClick={onClick} disabled>
        Archive
      </Button>,
    );
    await userEvent.click(screen.getByRole("button", { name: "Archive" }));
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("shows a keyboard hint without changing its action label", () => {
    render(<Button shortcut="C">Compose</Button>);
    const button = screen.getByRole("button", { name: "Compose" });
    expect(button).toHaveAttribute("aria-keyshortcuts", "C");
  });

  it("never submits a surrounding form by accident", () => {
    render(<Button>Go</Button>);
    expect(screen.getByRole("button")).toHaveAttribute("type", "button");
  });
});

describe("IconButton", () => {
  it("is named by its label", () => {
    render(<IconButton label="Collapse sidebar" icon={<span />} />);
    expect(screen.getByRole("button", { name: "Collapse sidebar" })).toBeInTheDocument();
  });
});

describe("TextInput", () => {
  it("is labelled independently of its placeholder", () => {
    render(<TextInput label="Search mail" placeholder="Search…" shortcut="/" />);
    expect(screen.getByRole("textbox", { name: "Search mail" })).toBeInTheDocument();
  });

  it("can be disabled", () => {
    render(<TextInput label="Search mail" disabled />);
    expect(screen.getByRole("textbox")).toBeDisabled();
  });
});

describe("Badge", () => {
  it("hides zero and missing counts", () => {
    const { container, rerender } = render(<Badge count={0} />);
    expect(container).toBeEmptyDOMElement();
    rerender(<Badge />);
    expect(container).toBeEmptyDOMElement();
    rerender(<Badge count={14} />);
    expect(container).toHaveTextContent("14");
  });
});

describe("state views", () => {
  it("EmptyState shows its copy and action", () => {
    render(<EmptyState title="Inbox zero" description="All read." action={<button>Go</button>} />);
    expect(screen.getByRole("heading", { name: "Inbox zero" })).toBeInTheDocument();
    expect(screen.getByText("All read.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Go" })).toBeInTheDocument();
  });

  it("ErrorState is announced as an alert", () => {
    render(<ErrorState title="Network error" action={<button>Retry sync</button>} />);
    expect(screen.getByRole("alert")).toHaveTextContent("Network error");
  });

  it("LoadingState exposes a named status", () => {
    render(<LoadingState title="Loading emails" description="Fetching headers..." />);
    expect(screen.getAllByRole("status")[0]).toHaveAccessibleName("Loading emails");
  });
});

describe("Banner", () => {
  it("uses alert for errors and status otherwise", () => {
    const { rerender } = render(<Banner tone="error">Failed</Banner>);
    expect(screen.getByRole("alert")).toHaveTextContent("Failed");
    rerender(<Banner>Saved</Banner>);
    expect(screen.getByRole("status")).toHaveTextContent("Saved");
  });
});

describe("Avatar", () => {
  it("derives initials safely", () => {
    expect(initialsOf("Sarah Chen")).toBe("SC");
    expect(initialsOf("  alex  ")).toBe("A");
    expect(initialsOf("")).toBe("?");
    render(<Avatar name="Alex Mercer" />);
    expect(screen.getByText("AM")).toBeInTheDocument();
  });
});
