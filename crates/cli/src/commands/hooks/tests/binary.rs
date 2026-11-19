//! Putting the handler binary in place.

use std::fs;

use super::super::Failure;
use super::super::binary::{Copied, install};
use super::{EXE_BYTES, Setup};

fn message(result: Result<Copied, Failure>) -> String {
    match result {
        Err(Failure(message)) => message,
        other => panic!("expected a message, got {other:?}"),
    }
}

#[test]
fn the_program_itself_is_left_as_is() {
    let setup = Setup::new();
    let target = setup.places().binary;
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    // The same file under another name, as when the handler runs `pult hooks install`.
    fs::hard_link(&setup.exe, &target).unwrap();
    assert_eq!(install(Some(&setup.exe), &target).unwrap(), Copied::InPlace);
    assert_eq!(fs::read(&target).unwrap(), EXE_BYTES);
    let (code, out, _) = setup.hooks_in(
        &{
            let mut ctx = setup.ctx();
            ctx.exe = Some(target.clone());
            ctx
        },
        &["install", "--yes"],
    );
    assert_eq!(code, std::process::ExitCode::SUCCESS);
    assert!(
        out.contains(&format!(
            "Handler binary: {} is this program, left as is\n",
            target.display()
        )),
        "{out}"
    );
}

#[test]
fn a_missing_program_leaves_no_temp_file() {
    let setup = Setup::new();
    let target = setup.places().binary;
    let missing = setup.exe.with_file_name("gone");
    let text = message(install(Some(&missing), &target));
    assert!(
        text.starts_with("cannot install the handler binary at "),
        "{text}"
    );
    let dir = target.parent().unwrap();
    assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
}

#[test]
fn a_failed_rename_leaves_no_temp_file() {
    let setup = Setup::new();
    let target = setup.places().binary;
    // A folder with something in it cannot be replaced by a file.
    fs::create_dir_all(target.join("inside")).unwrap();
    message(install(Some(&setup.exe), &target));
    let dir = target.parent().unwrap();
    let names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["pult"]);
    assert!(target.join("inside").is_dir());
}

#[test]
fn an_unknown_program_is_an_error() {
    let setup = Setup::new();
    let text = message(install(None, &setup.places().binary));
    assert_eq!(
        text,
        "cannot find the running pult program to install as the handler"
    );
}
