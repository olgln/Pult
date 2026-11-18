// Tests for the terminal placeholder: hint, "cannot be opened here" note, error text.
import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import TerminalPlaceholder from "./TerminalPlaceholder.svelte";
import { makeSession } from "../testing/session";

describe("TerminalPlaceholder", () => {
  it("is the terminal region with a hint", () => {
    render(TerminalPlaceholder, { session: makeSession() });
    const region = screen.getByRole("region", { name: "Terminal" });
    expect(region.textContent).toContain("The terminal is not connected yet.");
  });

  it("explains why a session outside tmux cannot be opened", () => {
    render(TerminalPlaceholder, { session: makeSession({ place: "terminal" }) });
    expect(screen.getByRole("region").textContent).toContain("Open in another terminal.");
    expect(screen.queryByText("The terminal is not connected yet.")).toBeNull();
  });

  it("shows the error of a failed session", () => {
    render(TerminalPlaceholder, {
      session: makeSession({ status: "error", error: "server_error" }),
    });
    expect(screen.getByText("server_error")).toBeTruthy();
  });
});
