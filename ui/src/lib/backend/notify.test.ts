// Tests for the notification wrapper: granted, asked once, denial remembered, failures swallowed, the real plugin.
import { describe, expect, it, vi } from "vitest";
import { makeNotify, notify, type NotificationApi } from "./notify";
import { sendNotification } from "@tauri-apps/plugin-notification";

vi.mock("@tauri-apps/plugin-notification", () => ({
  isPermissionGranted: vi.fn(() => Promise.resolve(true)),
  requestPermission: vi.fn(),
  sendNotification: vi.fn(),
}));

function fakeApi(granted: boolean, answer: NotificationPermission = "granted") {
  return {
    isPermissionGranted: vi.fn(() => Promise.resolve(granted)),
    requestPermission: vi.fn(() => Promise.resolve(answer)),
    sendNotification: vi.fn(),
  } satisfies NotificationApi;
}

describe("makeNotify", () => {
  it("sends right away when permission is granted", async () => {
    const api = fakeApi(true);
    await makeNotify(api)("Fix login", "Needs you · acme-api");
    expect(api.requestPermission).not.toHaveBeenCalled();
    expect(api.sendNotification).toHaveBeenCalledExactlyOnceWith({
      title: "Fix login",
      body: "Needs you · acme-api",
    });
  });

  it("asks once when permission is not granted, and sends when the user agrees", async () => {
    const api = fakeApi(false, "granted");
    const send = makeNotify(api);
    await Promise.all([send("a", "1"), send("b", "2")]);
    expect(api.requestPermission).toHaveBeenCalledOnce();
    expect(api.sendNotification.mock.calls).toEqual([
      [{ title: "a", body: "1" }],
      [{ title: "b", body: "2" }],
    ]);
  });

  it("remembers a denial: never asks again and sends nothing", async () => {
    const api = fakeApi(false, "denied");
    const send = makeNotify(api);
    await send("a", "1");
    await send("b", "2");
    expect(api.requestPermission).toHaveBeenCalledOnce();
    expect(api.sendNotification).not.toHaveBeenCalled();
  });

  it("treats a failed request as a denial", async () => {
    const api = fakeApi(false);
    api.requestPermission.mockRejectedValueOnce(new Error("no window"));
    const send = makeNotify(api);
    await send("a", "1");
    await send("b", "2");
    expect(api.requestPermission).toHaveBeenCalledOnce();
    expect(api.sendNotification).not.toHaveBeenCalled();
  });

  it("swallows a failing permission check and a failing send", async () => {
    const api = fakeApi(true);
    api.isPermissionGranted.mockRejectedValueOnce(new TypeError("Notification is undefined"));
    const send = makeNotify(api);
    await expect(send("a", "1")).resolves.toBeUndefined();
    api.sendNotification.mockImplementationOnce(() => {
      throw new Error("send failed");
    });
    await expect(send("b", "2")).resolves.toBeUndefined();
  });
});

describe("notify", () => {
  it("uses the notification plugin", async () => {
    await notify("Fix login", "Needs you · acme-api");
    expect(sendNotification).toHaveBeenCalledExactlyOnceWith({
      title: "Fix login",
      body: "Needs you · acme-api",
    });
  });
});
