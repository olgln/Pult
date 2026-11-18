// Tests for the empty main pane: the right line of guidance and a drag strip.
import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import EmptyState from "./EmptyState.svelte";

describe("EmptyState", () => {
  it("asks to pick a session when there are some", () => {
    const { container } = render(EmptyState, { hasSessions: true });
    expect(screen.getByText("Select a session on the left.")).toBeTruthy();
    expect(container.querySelector("[data-tauri-drag-region]")).not.toBeNull();
  });

  it("explains how to start when there are none", () => {
    render(EmptyState, { hasSessions: false });
    expect(screen.getByText("No sessions yet. Start one — pick a project folder.")).toBeTruthy();
  });
});
