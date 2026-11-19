// Tests for the search field: label, two-way query binding, focus with the text selected, Esc back to the terminal.
import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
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

  it("takes focus with its text selected through focus, and leaves ⌘K to the window", () => {
    const { component } = render(SearchField, { query: "acme" });
    const box = screen.getByRole<HTMLInputElement>("searchbox");
    const event = new KeyboardEvent("keydown", { key: "k", metaKey: true, cancelable: true });
    window.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(false);
    expect(document.activeElement).not.toBe(box);
    component.focus();
    expect(document.activeElement).toBe(box);
    expect([box.selectionStart, box.selectionEnd]).toEqual([0, 4]);
  });
});

describe("SearchField Escape", () => {
  afterEach(() => {
    document.getElementById("screen")?.remove();
  });

  function typed() {
    let query = "acme";
    const { component } = render(SearchField, {
      get query() {
        return query;
      },
      set query(value: string) {
        query = value;
      },
    });
    const box = screen.getByRole<HTMLInputElement>("searchbox");
    component.focus();
    return { box, query: () => query };
  }

  it("clears the text and gives the keyboard to the shown terminal", async () => {
    document.body.insertAdjacentHTML(
      "beforeend",
      `<section id="screen" data-terminal-shown><textarea id="term"></textarea></section>`,
    );
    const { box, query } = typed();
    await fireEvent.keyDown(box, { key: "a" });
    expect(document.activeElement).toBe(box);
    const event = new KeyboardEvent("keydown", { key: "Escape", cancelable: true, bubbles: true });
    box.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);
    expect(query()).toBe("");
    expect(document.activeElement?.id).toBe("term");
  });

  it("just lets go of the keyboard when no terminal is shown", async () => {
    const { component } = render(SearchField, { query: "acme" });
    const box = screen.getByRole<HTMLInputElement>("searchbox");
    component.focus();
    await fireEvent.keyDown(box, { key: "Escape" });
    expect(box.value).toBe("");
    expect(document.activeElement).toBe(document.body);
  });

  it("leaves an input method's Escape alone", async () => {
    const { box, query } = typed();
    await fireEvent.keyDown(box, { key: "Escape", isComposing: true });
    expect(query()).toBe("acme");
    expect(document.activeElement).toBe(box);
  });
});
