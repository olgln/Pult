// Tests for the terminal placeholder: the "cannot be opened here" note of sessions that run elsewhere.
import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import TerminalPlaceholder from "./TerminalPlaceholder.svelte";
import { makeSession } from "../testing/session";

describe("TerminalPlaceholder", () => {
  it("explains why a plain terminal session cannot be opened", () => {
    render(TerminalPlaceholder, { session: makeSession({ place: "terminal" }) });
    const region = screen.getByRole("region", { name: "Terminal" });
    expect(region.textContent).toContain("Open in another terminal.");
  });

  it("explains why a background job cannot be opened", () => {
    render(TerminalPlaceholder, { session: makeSession({ place: "background" }) });
    expect(screen.getByRole("region").textContent).toContain("Background job.");
  });

  it("explains why a session of unknown liveness is not opened", () => {
    render(TerminalPlaceholder, { session: makeSession({ liveness: "unknown", place: null }) });
    expect(screen.getByRole("region").textContent).toContain("could not tell");
  });

  it("has a general note for sessions that can be opened", () => {
    render(TerminalPlaceholder, { session: makeSession({ place: "pult" }) });
    expect(screen.getByRole("region").textContent).toContain("cannot be shown here");
  });
});
