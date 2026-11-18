// Tests for the "New session" dialog: folders, the picker, launch options and warnings, starting, keyboard and focus.
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import NewSessionDialog from "./NewSessionDialog.svelte";
import type { Folder } from "../../lib/sessions/new/folders";
import { CHANNELS_WARNING, RESUME_WARNING } from "../../lib/sessions/new/warnings";

const FOLDERS: Folder[] = [
  { cwd: "/home/dev/acme-api", project: "acme-api" },
  { cwd: "/work/docs-site", project: "docs-site" },
];

afterEach(() => {
  document.body.innerHTML = "";
});

function setup(props: Partial<{ folders: Folder[]; pick: () => Promise<string | null> }> = {}) {
  const onstart = vi.fn<(cwd: string, extra: string[]) => Promise<string | null>>(() =>
    Promise.resolve(null),
  );
  const onclose = vi.fn();
  const pick = vi.fn(() => Promise.resolve<string | null>(null));
  const view = render(NewSessionDialog, { folders: FOLDERS, onstart, onclose, pick, ...props });
  return { onstart, onclose, pick, ...view };
}

const dialog = () => screen.getByRole("dialog", { name: "New session" });
const list = () => screen.getByRole("listbox", { name: "Folder" });
const option = (name: RegExp) => screen.getByRole("option", { name });
const startButton = () => screen.getByRole<HTMLButtonElement>("button", { name: /Start/ });
const optionsField = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Launch options" });
const notes = () => dialog().querySelector(".notes")!.textContent?.trim();
const key = (target: EventTarget, k: string, init: KeyboardEventInit = {}) => {
  const event = new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(event);
  return event;
};
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("NewSessionDialog", () => {
  it("is a labelled modal with the recent folders, focused on the list, nothing chosen", () => {
    setup();
    expect(dialog().getAttribute("aria-modal")).toBe("true");
    expect(document.activeElement).toBe(list());
    const options = screen.getAllByRole("option");
    expect(options.map((o) => o.textContent)).toEqual(["acme-api ~/acme-api", "docs-site /work/docs-site"]);
    expect(options[0]!.title).toBe("/home/dev/acme-api");
    expect(options.every((o) => o.getAttribute("aria-selected") === "false")).toBe(true);
    expect(list().hasAttribute("aria-activedescendant")).toBe(false);
    expect(startButton().disabled).toBe(true);
    expect(optionsField().value).toBe("");
    expect(optionsField().placeholder).toBe("e.g. --model opus");
  });

  it("says when there are no recent folders and focuses the picker button", () => {
    setup({ folders: [] });
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(dialog().textContent).toContain("No recent folders.");
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Choose folder…" }));
  });

  it("chooses a folder on click and starts there with no extra arguments", async () => {
    const { onstart } = setup();
    await fireEvent.click(option(/docs-site/));
    expect(option(/docs-site/).getAttribute("aria-selected")).toBe("true");
    expect(list().getAttribute("aria-activedescendant")).toBe(option(/docs-site/).id);
    await fireEvent.click(list()); // between options: nothing changes
    expect(option(/docs-site/).getAttribute("aria-selected")).toBe("true");
    expect(startButton().disabled).toBe(false);
    await fireEvent.click(startButton());
    expect(onstart).toHaveBeenCalledExactlyOnceWith("/work/docs-site", []);
  });

  it("moves with the arrow keys and starts with Enter in the list", async () => {
    const { onstart } = setup();
    expect(key(list(), "Enter").defaultPrevented).toBe(true); // nothing highlighted: nothing starts
    expect(onstart).not.toHaveBeenCalled();
    expect(key(list(), "ArrowDown").defaultPrevented).toBe(true);
    await settle();
    expect(option(/acme-api/).getAttribute("aria-selected")).toBe("true");
    key(list(), "ArrowDown");
    key(list(), "ArrowUp");
    expect(key(list(), "a").defaultPrevented).toBe(false);
    key(list(), "Enter");
    expect(onstart).toHaveBeenCalledExactlyOnceWith("/home/dev/acme-api", []);
  });

  it("adds a folder from the picker, first, and chooses it; a cancel changes nothing", async () => {
    const pick = vi
      .fn<() => Promise<string | null>>()
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce("/home/dev/new-tool")
      .mockResolvedValueOnce("/work/docs-site");
    const { onstart } = setup({ pick });
    const chooser = screen.getByRole("button", { name: "Choose folder…" });
    await fireEvent.click(chooser);
    await settle();
    expect(screen.getAllByRole("option")).toHaveLength(2);
    await fireEvent.click(chooser);
    await waitFor(() => expect(screen.getAllByRole("option")).toHaveLength(3));
    expect(screen.getAllByRole("option")[0]!.textContent).toBe("new-tool ~/new-tool");
    expect(option(/new-tool/).getAttribute("aria-selected")).toBe("true");
    await fireEvent.click(startButton());
    expect(onstart).toHaveBeenLastCalledWith("/home/dev/new-tool", []);
    await fireEvent.click(chooser); // a recent folder: chosen, not listed twice
    await waitFor(() => expect(option(/docs-site/).getAttribute("aria-selected")).toBe("true"));
    expect(screen.getAllByRole("option")).toHaveLength(2);
    expect(pick).toHaveBeenCalledTimes(3);
  });

  it("shows why the picker could not open", async () => {
    setup({ pick: () => Promise.reject(new Error("dialog unavailable")) });
    await fireEvent.click(screen.getByRole("button", { name: "Choose folder…" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("Could not open the folder picker: dialog unavailable");
  });

  it("splits the launch options into arguments and starts with Enter in the field", async () => {
    const { onstart } = setup();
    await fireEvent.click(option(/acme-api/));
    await fireEvent.input(optionsField(), { target: { value: `--model opus --name "two words"` } });
    await fireEvent.submit(optionsField().form!);
    expect(onstart).toHaveBeenCalledExactlyOnceWith("/home/dev/acme-api", [
      "--model",
      "opus",
      "--name",
      "two words",
    ]);
  });

  it("will not start with an unclosed quote, and says why", async () => {
    setup();
    await fireEvent.click(option(/acme-api/));
    await fireEvent.input(optionsField(), { target: { value: "--name 'oops" } });
    expect(notes()).toBe("A single quote is not closed.");
    expect(startButton().disabled).toBe(true);
  });

  it("warns about a channel but allows it, and blocks resuming", async () => {
    const { onstart } = setup();
    await fireEvent.click(option(/acme-api/));
    await fireEvent.input(optionsField(), { target: { value: "--channels plugin:chat" } });
    expect(notes()).toBe(CHANNELS_WARNING.text);
    expect(startButton().disabled).toBe(false);
    await fireEvent.input(optionsField(), { target: { value: "--resume abc" } });
    expect(notes()).toBe(RESUME_WARNING.text);
    expect(startButton().disabled).toBe(true);
    key(list(), "Enter");
    expect(onstart).not.toHaveBeenCalled();
  });

  it("is busy while starting, cannot start twice, and shows the backend's answer", async () => {
    const answer = Promise.withResolvers<string | null>();
    const { onstart } = setup();
    onstart.mockReturnValueOnce(answer.promise);
    await fireEvent.click(option(/acme-api/));
    await fireEvent.click(startButton());
    expect(startButton().textContent?.trim()).toBe("Starting…");
    expect(startButton().disabled).toBe(true);
    expect(startButton().getAttribute("aria-busy")).toBe("true");
    key(list(), "Enter");
    await fireEvent.submit(optionsField().form!);
    expect(onstart).toHaveBeenCalledOnce();
    answer.resolve("The folder does not exist.");
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("The folder does not exist.");
    expect(startButton().textContent?.trim()).toBe("Start");
    expect(startButton().disabled).toBe(false);
    await fireEvent.input(optionsField(), { target: { value: "--verbose" } }); // editing clears it
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("shows a failure to start, and clears it when another folder is chosen", async () => {
    const { onstart } = setup();
    onstart.mockRejectedValueOnce("tmux failed");
    await fireEvent.click(option(/acme-api/));
    await fireEvent.click(startButton());
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("Could not start the session: tmux failed");
    await fireEvent.click(option(/docs-site/));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("closes on Cancel and on Escape", async () => {
    const { onclose } = setup();
    await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onclose).toHaveBeenCalledOnce();
    expect(key(window, "Escape").defaultPrevented).toBe(true);
    expect(onclose).toHaveBeenCalledTimes(2);
  });

  it("keeps Tab inside the dialog", () => {
    setup();
    const cancel = screen.getByRole("button", { name: "Cancel" });
    cancel.focus(); // the last enabled stop while Start is disabled
    expect(key(cancel, "Tab").defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(list());
    expect(key(list(), "Tab", { shiftKey: true }).defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(cancel);
  });

  it("gives focus back to where it was when it closes", () => {
    const opener = document.createElement("button");
    document.body.append(opener);
    opener.focus();
    const { unmount } = setup();
    expect(document.activeElement).toBe(list());
    unmount();
    expect(document.activeElement).toBe(opener);
  });
});
