// macOS notifications through Tauri's notification plugin: permission asked at most once per run, failures swallowed.
import * as plugin from "@tauri-apps/plugin-notification";

/** The plugin calls this module needs, so tests can pass fakes. */
export interface NotificationApi {
  isPermissionGranted(): Promise<boolean>;
  requestPermission(): Promise<NotificationPermission>;
  sendNotification(options: { title: string; body: string }): void;
}

export type Notify = (title: string, body: string) => Promise<void>;

/**
 * A `notify` with its own memory of the permission request: when permission is not
 * granted it asks once; after a denial (or a failed request) it never asks again and
 * sends nothing. Never rejects.
 */
export function makeNotify(api: NotificationApi): Notify {
  let request: Promise<boolean> | null = null;

  async function allowed(): Promise<boolean> {
    if (await api.isPermissionGranted()) return true;
    request ??= api.requestPermission().then(
      (answer) => answer === "granted",
      () => false,
    );
    return request;
  }

  return async (title, body) => {
    try {
      if (await allowed()) api.sendNotification({ title, body });
    } catch {
      // A notification is a courtesy: a failure must not disturb the window.
    }
  };
}

/** Shows a system notification; resolves even when it could not be shown. */
export const notify: Notify = makeNotify(plugin);
