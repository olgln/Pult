//! Invoke handlers. Thin: each one checks its arguments and calls `pult-core` or the
//! app's PTY modules.
//!
//! Terminal output travels over a Tauri `Channel` as raw bytes (`InvokeResponseBody::Raw`,
//! an `ArrayBuffer` in the UI): no JSON or base64 encoding, and Tauri passes payloads of
//! 1 KiB and more through its binary fetch path. The end of the output is one JSON message,
//! `{"exit":true}`.

use pult_core::log::log;
use tauri::State;
use tauri::ipc::{Channel, InvokeResponseBody};

use crate::attach::Attach;
use crate::links;
use crate::pty::{PtyEvent, TermSize};
use crate::sessions::SessionFeed;
use crate::terminals::Terminals;
use pult_core::model::Session;

/// Every command the UI may invoke.
pub fn handler<R: tauri::Runtime>() -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static
{
    tauri::generate_handler![
        app_version,
        terminal_open,
        terminal_write,
        terminal_resize,
        terminal_close,
        open_link,
        watch_sessions,
    ]
}

/// The message that ends a terminal's output stream.
pub const EXIT_MESSAGE: &str = r#"{"exit":true}"#;

/// The Pult version, shown in the window.
#[tauri::command]
pub fn app_version() -> String {
    pult_core::version().to_string()
}

/// Forwards PTY events to the UI's channel. A closed channel (window gone) is ignored.
fn channel_sink(channel: Channel<InvokeResponseBody>) -> impl FnMut(PtyEvent) + Send + 'static {
    move |event| {
        let body = match event {
            PtyEvent::Data(bytes) => InvokeResponseBody::Raw(bytes),
            PtyEvent::Exit => InvokeResponseBody::Json(EXIT_MESSAGE.to_string()),
        };
        let _ = channel.send(body);
    }
}

/// Opens a terminal on the session the pane shows and returns its id.
#[tauri::command(async)]
pub fn terminal_open(
    attach: State<'_, Attach>,
    terminals: State<'_, Terminals>,
    cols: u16,
    rows: u16,
    on_data: Channel<InvokeResponseBody>,
) -> Result<u32, String> {
    let size = TermSize::new(cols, rows).map_err(|e| e.to_string())?;
    let opened = attach
        .spawn_spec()
        .map_err(|e| e.to_string())
        .and_then(|spec| {
            let id = terminals
                .open(&spec, size, channel_sink(on_data))
                .map_err(|e| e.to_string())?;
            Ok((id, spec.argv.last().cloned().unwrap_or_default()))
        });
    match opened {
        Ok((id, target)) => {
            log(format!(
                "terminal {id}: attached to {target} at {cols}x{rows}"
            ));
            Ok(id)
        }
        Err(e) => {
            log(format!("terminal: open failed: {e}"));
            Err(e)
        }
    }
}

/// Sends typed or pasted text to a terminal. Runs on the main thread, so keystrokes stay
/// in order; it only queues the bytes.
#[tauri::command]
pub fn terminal_write(
    terminals: State<'_, Terminals>,
    id: u32,
    data: String,
) -> Result<(), String> {
    terminals
        .write(id, data.as_bytes())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn terminal_resize(
    terminals: State<'_, Terminals>,
    id: u32,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    let size = TermSize::new(cols, rows).map_err(|e| e.to_string())?;
    terminals.resize(id, size).map_err(|e| e.to_string())
}

/// Detaches the terminal; the tmux session keeps running.
#[tauri::command(async)]
pub fn terminal_close(terminals: State<'_, Terminals>, id: u32) {
    terminals.close(id);
    log(format!("terminal {id}: closed"));
}

/// Opens an `http`/`https` link in the default browser.
#[tauri::command(async)]
pub fn open_link(url: String) -> Result<(), String> {
    links::open_with(links::OPENER, &url).map_err(|e| {
        log(format!("link: {e}"));
        e.to_string()
    })
}

/// Sends the session list on `on_change` at once and again whenever it changes. A later
/// call (a reloaded window) replaces the channel.
#[tauri::command(async)]
pub fn watch_sessions(feed: State<'_, SessionFeed>, on_change: Channel<Vec<Session>>) {
    let count = feed.subscribe(Box::new(move |list| on_change.send(list.to_vec()).is_ok()));
    log(format!("sessions: watching, {count} session(s) sent"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use pult_core::dev::DEV_SESSION;
    use pult_core::testing::PrivateServer;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use tauri::Manager;

    #[test]
    fn app_version_comes_from_core() {
        assert_eq!(app_version(), pult_core::version());
    }

    type Messages = Arc<Mutex<Vec<InvokeResponseBody>>>;

    fn recording_channel() -> (Channel<InvokeResponseBody>, Messages) {
        let messages: Messages = Arc::default();
        let sink = messages.clone();
        let channel = Channel::new(move |body| {
            sink.lock().unwrap().push(body);
            Ok(())
        });
        (channel, messages)
    }

    fn output(messages: &Messages) -> String {
        let bytes: Vec<u8> = messages
            .lock()
            .unwrap()
            .iter()
            .filter_map(|m| match m {
                InvokeResponseBody::Raw(b) => Some(b.clone()),
                InvokeResponseBody::Json(_) => None,
            })
            .flatten()
            .collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn exited(messages: &Messages) -> bool {
        matches!(
            messages.lock().unwrap().last(),
            Some(InvokeResponseBody::Json(j)) if j == EXIT_MESSAGE
        )
    }

    fn app_with(attach: Attach) -> tauri::App<tauri::test::MockRuntime> {
        let app = tauri::test::mock_app();
        app.manage(attach);
        app.manage(Terminals::default());
        app
    }

    #[test]
    fn the_sink_sends_raw_bytes_then_the_exit_message() {
        let (channel, messages) = recording_channel();
        let mut sink = channel_sink(channel);
        sink(PtyEvent::Data(b"abc".to_vec()));
        sink(PtyEvent::Exit);
        assert_eq!(output(&messages), "abc");
        assert!(exited(&messages));
    }

    #[test]
    fn terminal_commands_drive_a_tmux_session_end_to_end() {
        let server = PrivateServer::start();
        let app = app_with(Attach {
            tmux: server.tmux().clone(),
            home: server.dir().to_path_buf(),
        });
        let (channel, messages) = recording_channel();
        let id = terminal_open(app.state(), app.state(), 90, 25, channel).unwrap();
        let target = format!("={DEV_SESSION}:");

        let clients = || server.query(&["list-clients", "-F", "#{client_width}x#{client_height}"]);
        assert!(server.wait_until(Duration::from_secs(5), || clients() == "90x25"));

        terminal_write(app.state(), id, "echo cmd-$((40+2))\r".into()).unwrap();
        assert!(server.wait_until(Duration::from_secs(5), || {
            server
                .query(&["capture-pane", "-p", "-t", &target])
                .contains("cmd-42")
        }));
        assert!(server.wait_until(Duration::from_secs(5), || {
            output(&messages).contains("cmd-42")
        }));

        terminal_resize(app.state(), id, 120, 40).unwrap();
        assert!(server.wait_until(Duration::from_secs(5), || clients() == "120x40"));
        assert_eq!(
            terminal_resize(app.state(), id + 1, 80, 24),
            Err("the terminal is closed".to_string())
        );
        assert_eq!(
            terminal_resize(app.state(), id, 0, 40),
            Err("invalid terminal size 0x40".to_string())
        );

        terminal_close(app.state(), id);
        assert!(exited(&messages));
        assert!(server.wait_until(Duration::from_secs(5), || clients().is_empty()));
        assert!(
            server
                .tmux()
                .has_session(&pult_core::tmux::SessionName::new(DEV_SESSION).unwrap())
                .unwrap()
        );
        assert_eq!(
            terminal_write(app.state(), id, "x".into()),
            Err("the terminal is closed".to_string())
        );
    }

    #[test]
    fn terminal_open_reports_bad_sizes_and_tmux_errors() {
        let app = app_with(Attach {
            tmux: pult_core::tmux::Tmux::new("/nonexistent/tmux"),
            home: "/".into(),
        });
        let (channel, _) = recording_channel();
        assert_eq!(
            terminal_open(app.state(), app.state(), 0, 0, channel),
            Err("invalid terminal size 0x0".to_string())
        );
        let (channel, _) = recording_channel();
        let error = terminal_open(app.state(), app.state(), 80, 24, channel).unwrap_err();
        assert!(error.starts_with("could not run tmux"), "{error}");
    }

    #[test]
    fn terminal_open_reports_spawn_errors() {
        // has-session and new-session "succeed" (`true`), but `true` as an attach client is
        // spawned fine and exits at once: the stream ends with the exit message.
        let app = app_with(Attach {
            tmux: pult_core::tmux::Tmux::new("/usr/bin/true"),
            home: "/".into(),
        });
        let (channel, messages) = recording_channel();
        let id = terminal_open(app.state(), app.state(), 80, 24, channel).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !exited(&messages) && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(exited(&messages));
        terminal_close(app.state(), id);
    }

    #[test]
    fn open_link_refuses_non_web_links() {
        assert!(
            open_link("file:///etc/hosts".into())
                .unwrap_err()
                .contains("not an http(s) link")
        );
    }
}
