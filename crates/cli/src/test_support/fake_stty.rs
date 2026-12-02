//! A stand-in `stty` for tests, so the picker's terminal screen never touches a real
//! terminal: it appends `$LC_ALL` and its arguments to a log, answers `-g` with
//! [`SAVED`] and `size` with a canned answer, and accepts everything else unless told
//! otherwise.

use std::fs;
use std::path::PathBuf;

use pult_core::testing::TempDir;

/// What the stand-in prints for `stty -g`.
pub const SAVED: &str = "gfmt1:cflag=4b00:saved";

/// The stand-in program in a temp folder, removed when dropped.
pub struct FakeStty {
    dir: TempDir,
}

impl FakeStty {
    /// A terminal of `rows` × `cols`.
    pub fn sized(rows: u16, cols: u16) -> Self {
        FakeStty::install(
            &format!("echo '{SAVED}'"),
            &format!("echo '{rows} {cols}'"),
            "",
        )
    }

    /// A terminal whose size cannot be read.
    pub fn without_size() -> Self {
        FakeStty::install(&format!("echo '{SAVED}'"), "exit 1", "")
    }

    /// A terminal that refuses raw input: `stty raw -echo` fails.
    pub fn without_raw() -> Self {
        FakeStty::install(&format!("echo '{SAVED}'"), "echo '24 80'", "raw) exit 1 ;;")
    }

    /// Standard input is not a terminal: `stty -g` fails.
    pub fn not_a_terminal() -> Self {
        FakeStty::install("echo 'stty: not a tty' >&2; exit 1", "exit 1", "")
    }

    /// `save` and `size` answer `-g` and `size`; `other` holds further `case` arms.
    fn install(save: &str, size: &str, other: &str) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let fake = FakeStty {
            dir: TempDir::new("fake-stty"),
        };
        let script = format!(
            "#!/bin/sh\necho \"$LC_ALL|$*\" >> '{log}'\ncase \"$1\" in\n\
             -g) {save} ;;\nsize) {size} ;;\n{other}\nesac\n",
            log = fake.log().display()
        );
        fs::write(fake.program(), script).unwrap();
        fs::set_permissions(fake.program(), fs::Permissions::from_mode(0o755)).unwrap();
        fake
    }

    pub fn program(&self) -> PathBuf {
        self.dir.path().join("stty")
    }

    fn log(&self) -> PathBuf {
        self.dir.path().join("calls")
    }

    /// Every call so far, in order, as `<LC_ALL>|<arguments>`.
    pub fn calls(&self) -> Vec<String> {
        let text = fs::read_to_string(self.log()).unwrap_or_default();
        text.lines().map(String::from).collect()
    }

    /// The calls a full run makes: save, size, raw mode, restore.
    pub fn full_run() -> Vec<String> {
        ["C|-g", "C|size", "C|raw -echo", &format!("C|{SAVED}")]
            .map(String::from)
            .to_vec()
    }
}
