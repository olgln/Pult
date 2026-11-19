// Tests for the settings dialog: the four controls from the current preferences, saving and closing, a failed save, Cancel and Esc, an unusable number.
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import SettingsDialog from "./SettingsDialog.svelte";
import type { Prefs } from "../../lib/backend/prefs";

afterEach(() => {
  document.body.innerHTML = "";
});

const initial: Prefs = { optionIsMeta: true, renderer: "webgl", notifications: false, historyPerProject: 5 };

function setup(props: Partial<{ error: string | null; initial: Prefs }> = {}) {
  const onsave = vi.fn<(next: Prefs) => Promise<boolean>>(() => Promise.resolve(true));
  const onclose = vi.fn();
  const view = render(SettingsDialog, { initial, onsave, onclose, ...props });
  return { onsave, onclose, ...view };
}

const box = (name: string) => screen.getByRole<HTMLInputElement>("checkbox", { name });
const radio = (name: string) => screen.getByRole<HTMLInputElement>("radio", { name });
const history = () =>
  screen.getByRole<HTMLInputElement>("spinbutton", { name: "History sessions shown per project" });
const save = () => screen.getByRole<HTMLButtonElement>("button", { name: "Save" });
const META = "Option key is Meta in the terminal";
const NOTIFY = "Notify when a session needs you";

describe("SettingsDialog", () => {
  it("is a labelled modal showing the current preferences with their hints", () => {
    setup();
    const dialog = screen.getByRole("dialog", { name: "Settings" });
    expect(document.activeElement).toBe(box(META));
    expect(box(META).checked).toBe(true);
    expect(box(NOTIFY).checked).toBe(false);
    expect(radio("WebGL").checked).toBe(true);
    expect(radio("DOM").checked).toBe(false);
    expect(screen.getByRole("group", { name: "Terminal renderer" })).toBeTruthy();
    expect(history().value).toBe("5");
    expect([history().min, history().max]).toEqual(["1", "50"]);
    expect(dialog.textContent).toContain("Off: Option types characters such as « » —");
    expect(dialog.textContent).toContain("Try DOM if glyphs look wrong.");
    expect(dialog.textContent).toContain("Applies to terminals opened from now on.");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("saves the edited preferences and closes", async () => {
    const { onsave, onclose } = setup();
    await fireEvent.click(box(META));
    await fireEvent.click(radio("DOM"));
    await fireEvent.click(box(NOTIFY));
    await fireEvent.input(history(), { target: { value: "12" } });
    await fireEvent.click(save());
    expect(onsave).toHaveBeenCalledExactlyOnceWith({
      optionIsMeta: false,
      renderer: "dom",
      notifications: true,
      historyPerProject: 12,
    });
    await waitFor(() => expect(onclose).toHaveBeenCalledOnce());
  });

  it("stays open when saving fails, showing why", async () => {
    const { onsave, onclose, rerender } = setup({ initial: { ...initial, renderer: "dom" } });
    onsave.mockResolvedValueOnce(false);
    await fireEvent.click(radio("WebGL"));
    await fireEvent.click(save());
    expect(onsave).toHaveBeenCalledExactlyOnceWith(initial);
    await rerender({ error: "Cannot save the settings: disk full" });
    expect(screen.getByRole("alert").textContent).toBe("Cannot save the settings: disk full");
    expect(onclose).not.toHaveBeenCalled();
  });

  it("cancels with Cancel and with Esc, saving nothing", async () => {
    const { onsave, onclose } = setup();
    await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(onclose).toHaveBeenCalledTimes(2);
    expect(onsave).not.toHaveBeenCalled();
  });

  it("disables Save while the number is empty or out of range", async () => {
    setup();
    await fireEvent.input(history(), { target: { value: "" } });
    expect(save().disabled).toBe(true);
    await fireEvent.input(history(), { target: { value: "51" } });
    expect(save().disabled).toBe(true);
    await fireEvent.input(history(), { target: { value: "50" } });
    expect(save().disabled).toBe(false);
  });
});
