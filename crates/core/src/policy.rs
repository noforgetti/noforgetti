//! Rules an organisation sets for everyone ("Regeln für die IT"): any setting can be fixed, and fixed settings
//! show a lock in the app and cannot be changed there. Two places, the registry winning over the file:
//!
//! - Windows registry `HKLM\SOFTWARE\Policies\Noforgetti` (Group Policy, Intune), then `HKCU\...` for per-user
//!   rules; each value is named after the setting, e.g. `recording.start_mode` = "Manual",
//!   `privacy.offline` = 1 (DWORD for switches and numbers).
//! - `policy.json` in the machine folder (`paths::machine_dir()`): `{ "privacy.offline": true }`.
//!
//! A key that names a whole group (`"summary"`) is not allowed: rules name single settings, so the list in
//! the admin guide is the complete list of what can be fixed.

use crate::{config::Config, paths};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Clone, Debug, Default)]
pub struct Policy {
    values: BTreeMap<String, Value>,
}

static CURRENT: OnceLock<Policy> = OnceLock::new();

impl Policy {
    /// Reads the rules once per run; they change by redeploying, which restarts the app anyway.
    pub fn load() -> Self {
        CURRENT.get_or_init(Self::read).clone()
    }

    fn read() -> Self {
        let mut values = BTreeMap::new();
        let file = paths::machine_dir().join("policy.json");
        if !file.exists() {
            // No rules from a file.
        } else if !(placed_by_admin(&file) && placed_by_admin(&paths::machine_dir())) {
            log::warn!("policy.json ignored: it and its folder must belong to the administrators or the system");
        } else if let Ok(text) = paths::read_text(&file) {
            match serde_json::from_str::<Map<String, Value>>(&text) {
                Ok(map) => values.extend(map),
                Err(e) => log::warn!("policy.json unreadable: {e}"),
            }
        }
        #[cfg(windows)]
        values.extend(registry());
        if !values.is_empty() {
            log::info!("organisation rules: {}", values.keys().cloned().collect::<Vec<_>>().join(", "));
        }
        Self { values }
    }

    pub fn from_map(values: BTreeMap<String, Value>) -> Self {
        Self { values }
    }

    /// True when any rule is set: the app then says "managed by your organisation" where it matters
    /// (licence card, first start skips what is fixed).
    pub fn managed(&self) -> bool {
        !self.values.is_empty()
    }

    pub fn locked(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    pub fn apply(&self, config: &mut Config) {
        if self.values.is_empty() {
            return;
        }
        let Ok(mut tree) = serde_json::to_value(&*config) else { return };
        // One rule at a time, each checked: a rule with a value of the wrong kind must not sink the others.
        for (key, value) in &self.values {
            let mut trial = tree.clone();
            if set(&mut trial, key, value) && serde_json::from_value::<Config>(trial.clone()).is_ok() {
                tree = trial;
            } else {
                log::warn!("organisation rule {key} names no setting or has the wrong type, ignored");
            }
        }
        if let Ok(fixed) = serde_json::from_value(tree) {
            *config = fixed;
        }
    }
}

/// Whether an administrator or a deployment tool put this there. Every user may make folders in ProgramData, and rules
/// name a program to start and a server to send transcripts to: one user must not set them for another.
#[cfg(windows)]
pub fn placed_by_admin(path: &std::path::Path) -> bool {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
    use windows::Win32::Security::{IsWellKnownSid, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, WinBuiltinAdministratorsSid, WinLocalSystemSid};
    // A folder named by the environment belongs to a test or to the user alone.
    if std::env::var_os("NOFORGETTI_MACHINE_DIR").is_some_and(|d| !d.is_empty()) {
        return true;
    }
    let (mut owner, mut descriptor) = (PSID::default(), PSECURITY_DESCRIPTOR::default());
    unsafe {
        let read = GetNamedSecurityInfoW(&windows::core::HSTRING::from(path), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, Some(&mut owner), None, None, None, &mut descriptor).is_ok();
        let admin = read && [WinBuiltinAdministratorsSid, WinLocalSystemSid].iter().any(|kind| IsWellKnownSid(owner, *kind).as_bool());
        if read {
            LocalFree(Some(HLOCAL(descriptor.0)));
        }
        admin
    }
}

/// Only an administrator can write to /Library and /etc.
#[cfg(not(windows))]
pub fn placed_by_admin(_: &std::path::Path) -> bool {
    true
}

/// Sets `a.b` in the tree, keeping the type of the existing value (a DWORD 1 becomes `true` for a switch).
fn set(tree: &mut Value, key: &str, value: &Value) -> bool {
    let mut node = tree;
    let mut parts = key.split('.').peekable();
    while let Some(part) = parts.next() {
        let Some(obj) = node.as_object_mut() else { return false };
        let Some(child) = obj.get_mut(part) else { return false };
        if parts.peek().is_none() {
            let coerced = match (&*child, value) {
                (Value::Bool(_), Value::Number(n)) => Value::Bool(n.as_i64().unwrap_or(0) != 0),
                (Value::Bool(_), Value::String(s)) => Value::Bool(matches!(s.to_ascii_lowercase().as_str(), "1" | "true" | "yes")),
                // Whole numbers stay whole: a float 45.0 would not fit an integer setting and sink every rule.
                (Value::Number(_), Value::String(s)) => match s.trim().parse::<i64>() {
                    Ok(i) => Value::from(i),
                    Err(_) => match s.trim().parse::<f64>().ok().and_then(serde_json::Number::from_f64) {
                        Some(n) => Value::Number(n),
                        None => return false,
                    },
                },
                (Value::Array(_), Value::String(s)) => Value::Array(s.split(';').filter(|p| !p.is_empty()).map(|p| Value::String(p.trim().into())).collect()),
                (Value::Object(_), _) => return false,
                (_, v) => v.clone(),
            };
            *child = coerced;
            return true;
        }
        node = child;
    }
    false
}

#[cfg(windows)]
fn registry() -> BTreeMap<String, Value> {
    use winreg::enums::*;
    let mut out = BTreeMap::new();
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let Ok(key) = winreg::RegKey::predef(root).open_subkey("SOFTWARE\\Policies\\Noforgetti") else { continue };
        for (name, raw) in key.enum_values().flatten() {
            // The machine-wide rule wins over a per-user one for the same setting.
            if out.contains_key(&name) {
                continue;
            }
            let value = match raw.vtype {
                REG_DWORD => key.get_value::<u32, _>(&name).map(|n| Value::from(n)).ok(),
                REG_SZ | REG_EXPAND_SZ => key.get_value::<String, _>(&name).map(Value::String).ok(),
                _ => None,
            };
            if let Some(v) = value {
                out.insert(name, v);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_override_settings_and_keep_types() {
        let policy = Policy::from_map(BTreeMap::from([
            ("recording.start_mode".to_string(), Value::from("Manual")),
            ("privacy.offline".to_string(), Value::from(1)),
            ("recording.minimum_seconds".to_string(), Value::from("45")),
            ("recording.disabled_apps".to_string(), Value::from("whatsapp;signal")),
            ("summary".to_string(), Value::from("x")),
            ("no.such".to_string(), Value::from(1)),
        ]));
        let mut c = Config::default();
        policy.apply(&mut c);
        assert_eq!(c.recording.start_mode, "Manual");
        assert!(c.privacy.offline);
        assert_eq!(c.recording.minimum_seconds, 45);
        assert_eq!(c.recording.disabled_apps, vec!["whatsapp", "signal"]);
        assert!(policy.locked("privacy.offline") && !policy.locked("privacy.crash_reports"));
        assert!(policy.managed());
    }
}
