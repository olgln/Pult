// Tests for the search field: label, two-way query binding, ⌘K focus.
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import SearchField from "./SearchField.svelte";

describe("SearchField", () => {
  it("is a labelled search box", () => {
    render(SearchField);
    const box = screen.getByRole("searchbox", { name: "Search sessions" });
    expect(box.getAttribute("placeholder")).toBe("Search sessions");
  });

  it("shows the query it is given and reports edits", async () => {
    let query = "acme";
    render(SearchField, {
      get query() {
        return query;
      },
      set query(value: string) {
        query = value;
      },
    });
    const box = screen.getByRole<HTMLInputElement>("searchbox");
    expect(box.value).toBe("acme");
    await fireEvent.input(box, { target: { value: "docs" } });
    expect(query).toBe("docs");
  });

  it("takes focus on ⌘K and ignores other keys", async () => {
    render(SearchField);
    const box = screen.getByRole("searchbox");
    await fireEvent.keyDown(window, { key: "j", metaKey: true });
    expect(document.activeElement).not.toBe(box);
    const event = new KeyboardEvent("keydown", { key: "k", metaKey: true, cancelable: true });
    window.dispatchEvent(event);
    expect(document.activeElement).toBe(box);
    expect(event.defaultPrevented).toBe(true);
  });
});
