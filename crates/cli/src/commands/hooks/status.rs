//! `pult hooks status`: whether Pult's hooks are in the settings and the handler is there.

use pult_core::hooks::settings::{self, Action, Installed};
use serde_json::Value;

use super::{Outcome, Places};

/// The hooks' state, the settings path and whether the handler binary exists. A
/// missing settings file reads as "not installed"; an unreadable or invalid one fails.
pub fn run(places: &Places) -> Outcome {
    // Planning reads and checks the file the same way install does.
    let plan = settings::plan(&places.settings, Action::Install)?;
    // Empty when the file is missing or blank: nothing is installed.
    let current: Value = serde_json::from_str(&plan.before).unwrap_or(Value::Null);
    let state = match settings::installed(&current) {
        Installed::All => "installed".to_string(),
        Installed::None => "not installed".to_string(),
        Installed::Partial { missing } => {
            format!("partly installed, missing: {}", missing.join(", "))
        }
    };
    let handler = if places.binary.is_file() {
        "present"
    } else {
        "missing"
    };
    Ok(format!(
        "Pult hooks: {state}\nSettings file: {}\nHandler binary: {} ({handler})\n",
        places.settings.display(),
        places.binary.display()
    ))
}
