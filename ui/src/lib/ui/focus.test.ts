// Tests for the dialog focus trap: which elements are tab stops, wrapping at both ends, other keys.
import { afterEach, describe, expect, it } from "vitest";
import { tabStops, trapTab } from "./focus";

afterEach(() => {
  document.body.innerHTML = "";
});

function setup(html: string) {
  document.body.innerHTML = `<button id="outside">Outside</button><div id="root">${html}</div>`;
  return document.getElementById("root")!;
}

const tab = (shiftKey = false, key = "Tab") =>
  new KeyboardEvent("keydown", { key, shiftKey, cancelable: true });
const focused = () => document.activeElement?.id;

describe("tabStops", () => {
  it("lists enabled focusable elements, without tabindex -1 or disabled ones", () => {
    const root = setup(`
      <button id="a">A</button>
      <button id="off" disabled>Off</button>
      <input id="b" />
      <li id="skip" tabindex="-1">Skip</li>
      <ul id="c" tabindex="0"></ul>
      <a id="d" href="#x">D</a>
      <a id="nolink">No link</a>
    `);
    expect(tabStops(root).map((e) => e.id)).toEqual(["a", "b", "c", "d"]);
  });
});

describe("trapTab", () => {
  const html = `<button id="first">First</button><button id="mid">Mid</button><button id="last">Last</button>`;

  it("wraps Tab from the last stop to the first, and Shift+Tab back", () => {
    const root = setup(html);
    document.getElementById("last")!.focus();
    const forward = tab();
    trapTab(forward, root);
    expect(forward.defaultPrevented).toBe(true);
    expect(focused()).toBe("first");
    const back = tab(true);
    trapTab(back, root);
    expect(back.defaultPrevented).toBe(true);
    expect(focused()).toBe("last");
  });

  it("leaves moves inside alone", () => {
    const root = setup(html);
    document.getElementById("mid")!.focus();
    for (const shift of [false, true]) {
      const event = tab(shift);
      trapTab(event, root);
      expect(event.defaultPrevented).toBe(false);
    }
    expect(focused()).toBe("mid");
  });

  it("brings focus from outside back in", () => {
    const root = setup(html);
    document.getElementById("outside")!.focus();
    trapTab(tab(), root);
    expect(focused()).toBe("first");
    document.getElementById("outside")!.focus();
    trapTab(tab(true), root);
    expect(focused()).toBe("last");
  });

  it("keeps focus put when there is nothing to focus", () => {
    const root = setup("<p>Nothing here</p>");
    const event = tab();
    trapTab(event, root);
    expect(event.defaultPrevented).toBe(true);
  });

  it("ignores other keys", () => {
    const root = setup(html);
    document.getElementById("last")!.focus();
    const event = tab(false, "Enter");
    trapTab(event, root);
    expect(event.defaultPrevented).toBe(false);
    expect(focused()).toBe("last");
  });
});
