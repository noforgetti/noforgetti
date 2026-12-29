//! Rules an organisation sets for everyone ("Regeln für die IT"): any setting can be fixed, and fixed settings
//! show a lock in the app and cannot be changed there. Two places, the registry winning over the file:
//!
//! - Windows registry `HKLM\SOFTWARE\Policies\Noforgetti` (Group Policy, Intune), then `HKCU\...` for per-user
//!   rules; each value is named after the setting, e.g. `recording.start_mode` = "Manual",
//!   `privacy.offline` = 1 (DWORD for switches and numbers). The templates in `policies/` write the same values.
//! - `policy.json` in the machine folder (`paths::machine_dir()`): `{ "privacy.offline": true }`.
//!
//! A key that names a whole group (`"summary"`) is not allowed: rules name single settings, so the list in
//! the admin guide is the complete list of what can be fixed.

use crate::i18n::t;
use crate::{config::Config, detect, models, paths, summary};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Policy {
    values: BTreeMap<String, Value>,
}

/// The rules that count now.
static CURRENT: Mutex<Option<Policy>> = Mutex::new(None);

impl Policy {
    /// The rules as they were read last.
    pub fn load() -> Self {
        let read = || {
            let policy = Self::with_registry(from_file().unwrap_or_else(|why| {
                log::warn!("policy.json ignored: {why}");
                BTreeMap::new()
            }));
            policy.say();
            policy
        };
        CURRENT.lock().unwrap().get_or_insert_with(read).clone()
    }

    /// Reads them again: Group Policy and Intune change them while the app runs, and it runs for weeks. `None` when nothing
    /// is different, or when `policy.json` cannot be read right now: a file that is being written unlocks nothing.
    pub fn changed() -> Option<Self> {
        let before = Self::load();
        let now = Some(Self::with_registry(from_file().ok()?)).filter(|now| *now != before)?;
        now.say();
        *CURRENT.lock().unwrap() = Some(now.clone());
        Some(now)
    }

    /// The registry wins over the file.
    fn with_registry(mut values: BTreeMap<String, Value>) -> Self {
        registry().into_iter().for_each(|(_, rules)| values.extend(rules));
        Self { values }
    }

    fn say(&self) {
        if !self.values.is_empty() {
            log::info!("organisation rules: {}", self.values.keys().cloned().collect::<Vec<_>>().join(", "));
        }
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
            match lay(&tree, key, value) {
                Ok(with_it) => tree = with_it,
                Err(why) => log::warn!("organisation rule {key} ignored: {why}"),
            }
        }
        if let Ok(fixed) = serde_json::from_value::<Config>(tree) {
            // What the file never holds is not in the tree either.
            let (damaged, people) = (config.damaged, config.transcription.people);
            *config = fixed;
            (config.damaged, config.transcription.people) = (damaged, people);
        }
    }
}

/// The words a setting knows, where it does not take any text. Empty: it does.
fn choices(key: &str) -> Vec<&'static str> {
    match key {
        "general.appearance" => vec!["System", "Light", "Dark"],
        "general.language" => vec!["auto", "de", "en"],
        "recording.start_mode" => vec!["Ask", "Always", "Manual"],
        "summary.api_provider" => summary::api::PROVIDERS.iter().map(|p| p.id).collect(),
        "summary.local_model" => summary::local::MODELS.iter().map(|m| m.id).collect(),
        "summary.provider" => vec!["local", "ollama", "api", "chatgpt"],
        "transcription.model" => models::offered().map(|m| m.id).collect(),
        _ => vec![],
    }
}

/// Adds one rule to the file `policy.json`; the others in it stay. A file that cannot be read is left as it is.
pub fn add(file: &std::path::Path, key: &str, value: Value) -> anyhow::Result<()> {
    let mut rules: serde_json::Map<String, Value> = match paths::read_text(file) {
        Ok(text) if !text.trim().is_empty() => serde_json::from_str(&text)?,
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
        _ => Default::default(),
    };
    rules.insert(key.into(), value);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    Ok(std::fs::write(file, serde_json::to_string_pretty(&rules)?)?)
}

/// The settings with this one rule laid over them, or why it does not count.
fn lay(tree: &Value, key: &str, value: &Value) -> Result<Value, String> {
    if !tree.pointer(&format!("/{}", key.replace('.', "/"))).is_some_and(|there| !there.is_object()) {
        return Err(t("there is no setting of this name", "eine Einstellung mit diesem Namen gibt es nicht").into());
    }
    let mut value = value.clone();
    if let Value::String(text) = &mut value {
        let known = choices(key);
        if let Some(word) = known.iter().find(|w| w.eq_ignore_ascii_case(text.trim())) {
            *text = word.to_string(); // "manual" means "Manual"
        } else if !known.is_empty() && !text.is_empty() {
            return Err(format!("{} {}", t("it can only be", "möglich ist nur"), known.join(", ")));
        } else if key.starts_with("general.") {
            *text = with_variables(text);
        }
    }
    let mut trial = tree.clone();
    if set(&mut trial, key, &value) && serde_json::from_value::<Config>(trial.clone()).is_ok() { Ok(trial) } else { Err(t("the value is of the wrong kind", "der Wert ist von der falschen Art").into()) }
}

/// One rule for all users can name each one's own folder: `%USERPROFILE%\Noforgetti`.
fn with_variables(text: &str) -> String {
    let variable = regex::Regex::new("%([^%]+)%").expect("a fixed pattern");
    variable.replace_all(text, |found: &regex::Captures| std::env::var(&found[1]).unwrap_or_else(|_| found[0].into())).into_owned()
}

/// What `--policy` prints: every rule, where it comes from and whether it counts, then what lies on the computer for
/// everyone. False when a rule or the file does not count.
pub fn report() -> (String, bool) {
    let mut lines = Vec::new();
    let mut good = true;
    // The strongest first.
    let mut places: Vec<(&str, BTreeMap<String, Value>)> = registry().into_iter().rev().collect();
    match from_file() {
        Ok(rules) => places.push(("policy.json", rules)),
        Err(why) => {
            good = false;
            lines.push(format!("{}  {}: {why}", t("IGNORED ", "IGNORIERT"), paths::machine_dir().join("policy.json").display()));
        }
    }
    let defaults = serde_json::to_value(Config::default()).unwrap_or_default();
    let mut seen: BTreeMap<String, &str> = BTreeMap::new();
    for (place, rules) in &places {
        for (key, value) in rules {
            let shown = value.as_str().map_or_else(|| value.to_string(), String::from);
            let (word, why) = match (seen.get(key), lay(&defaults, key, value)) {
                (_, Err(why)) => (t("IGNORED ", "IGNORIERT"), Some(why)),
                (Some(stronger), _) => (t("replaced", "ersetzt  "), Some(t("the value from {} counts", "es gilt der Wert aus {}").replace("{}", stronger))),
                (None, Ok(tree)) => (t("counts  ", "gilt     "), unknown_apps(key, &tree)),
            };
            good &= why.is_none() || seen.contains_key(key);
            seen.entry(key.clone()).or_insert(place);
            lines.push(format!("{word}  {key} = {shown}  ({place}){}", why.map(|w| format!(": {w}")).unwrap_or_default()));
        }
    }
    if lines.is_empty() {
        lines.push(t("No rules.", "Keine Regeln.").into());
    }
    lines.push(String::new());
    let folder = paths::computer_models_dir();
    for model in models::SPEECH.iter().filter(|m| m.installed_in(&folder)) {
        let usable = model.files.iter().all(|f| placed_by_admin(&folder.join(f.path)));
        good &= usable;
        lines.push(format!("{} {}{}", t("Speech model for everyone:", "Sprachmodell für alle:"), model.name,
            if usable { "" } else { t(" (IGNORED: the files must belong to the administrators or the system)", " (IGNORIERT: Die Dateien müssen den Administratoren oder dem System gehören)") }));
    }
    let license = paths::machine_dir().join("license.json");
    if license.exists() {
        lines.push(match crate::license::for_everyone() {
            Some(l) => format!("{} {}, {} {}", t("Licence for everyone:", "Lizenz für alle:"), l.name, t("until", "bis"), l.valid_until),
            None => {
                good = false;
                format!("{} {}", license.display(), t("is not a valid licence file", "ist keine gültige Lizenzdatei"))
            }
        });
    }
    (lines.join("\n").trim_end().to_string(), good)
}

/// Names in the list of switched-off apps that no app has. The others in the list still count.
fn unknown_apps(key: &str, tree: &Value) -> Option<String> {
    let list = tree.pointer("/recording/disabled_apps").filter(|_| key == "recording.disabled_apps")?;
    let unknown: Vec<&str> = list.as_array()?.iter().filter_map(Value::as_str).filter(|id| !detect::apps::APPS.iter().any(|a| a.id.eq_ignore_ascii_case(id))).collect();
    (!unknown.is_empty()).then(|| format!("{} {}", t("no app is called", "keine App heißt"), unknown.join(", ")))
}

/// The rules in `policy.json`, or why the file does not count.
fn from_file() -> Result<BTreeMap<String, Value>, String> {
    let file = paths::machine_dir().join("policy.json");
    if !file.exists() {
        return Ok(BTreeMap::new());
    }
    if !(placed_by_admin(&file) && placed_by_admin(&paths::machine_dir())) {
        return Err(t("the file and its folder must belong to the administrators or the system", "die Datei und ihr Ordner müssen den Administratoren oder dem System gehören").into());
    }
    let text = paths::read_text(&file).map_err(|e| e.to_string())?;
    serde_json::from_str::<Map<String, Value>>(&text).map(|rules| rules.into_iter().collect()).map_err(|e| e.to_string())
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

/// The file belongs to the system's administrator, and nobody else may write to it.
#[cfg(not(windows))]
pub fn placed_by_admin(path: &std::path::Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    // A folder named by the environment belongs to a test or to the user alone.
    std::env::var_os("NOFORGETTI_MACHINE_DIR").is_some_and(|d| !d.is_empty()) || std::fs::metadata(path).is_ok_and(|m| m.uid() == 0 && m.mode() & 0o022 == 0)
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
                // A word nobody knows is no "off": a rule that forbids something would allow it.
                (Value::Bool(_), Value::String(s)) => match s.trim().to_lowercase().as_str() {
                    "1" | "true" | "yes" | "on" | "enabled" | "ja" | "an" => Value::Bool(true),
                    "0" | "false" | "no" | "off" | "disabled" | "nein" | "aus" => Value::Bool(false),
                    _ => return false,
                },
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

/// The rules in the registry. The machine-wide ones come last, because they win over a user's for the same setting.
#[cfg(windows)]
fn registry() -> Vec<(&'static str, BTreeMap<String, Value>)> {
    use winreg::enums::*;
    let read = |root| {
        let mut out = BTreeMap::new();
        let Ok(key) = winreg::RegKey::predef(root).open_subkey("SOFTWARE\\Policies\\Noforgetti") else { return out };
        for (name, raw) in key.enum_values().flatten() {
            let value = match raw.vtype {
                REG_DWORD => key.get_value::<u32, _>(&name).map(Value::from).ok(),
                REG_SZ | REG_EXPAND_SZ => key.get_value::<String, _>(&name).map(Value::String).ok(),
                REG_MULTI_SZ => key.get_value::<Vec<String>, _>(&name).map(Value::from).ok(),
                _ => None,
            };
            // Of another type it is reported as of the wrong kind.
            out.insert(name, value.unwrap_or(Value::Null));
        }
        out
    };
    vec![("HKCU", read(HKEY_CURRENT_USER)), ("HKLM", read(HKEY_LOCAL_MACHINE))]
}

#[cfg(not(windows))]
fn registry() -> Vec<(&'static str, BTreeMap<String, Value>)> {
    vec![]
}

/// The templates for Group Policy and Intune, by their place in a `PolicyDefinitions` folder.
const TEMPLATES: [(&str, &str); 3] = [
    ("Noforgetti.admx", include_str!("../policies/Noforgetti.admx")),
    ("en-US/Noforgetti.adml", include_str!("../policies/en-US/Noforgetti.adml")),
    ("de-DE/Noforgetti.adml", include_str!("../policies/de-DE/Noforgetti.adml")),
];

/// Writes the templates into `folder`.
pub fn write_templates(folder: &std::path::Path) -> std::io::Result<()> {
    for (name, text) in TEMPLATES {
        let file = folder.join(name);
        std::fs::create_dir_all(file.parent().unwrap_or(folder))?;
        std::fs::write(file, text)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_is_added_beside_the_others() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Noforgetti").join("policy.json");
        add(&file, "privacy.offline", true.into()).unwrap();
        std::fs::write(&file, "\u{feff}{\"summary.provider\": \"local\", \"privacy.offline\": false}").unwrap();
        add(&file, "privacy.offline", true.into()).unwrap();
        let rules: BTreeMap<String, Value> = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((rules["privacy.offline"].clone(), rules["summary.provider"].clone()), (Value::from(true), Value::from("local")));
        std::fs::write(&file, "{ broken").unwrap();
        assert!(add(&file, "privacy.offline", true.into()).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ broken", "somebody still wants to mend it");
    }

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
        c.damaged = true;
        policy.apply(&mut c);
        assert!(c.damaged, "the app still says that the settings file is damaged");
        assert_eq!(c.recording.start_mode, "Manual");
        assert!(c.privacy.offline);
        assert_eq!(c.recording.minimum_seconds, 45);
        assert_eq!(c.recording.disabled_apps, vec!["whatsapp", "signal"]);
        assert!(policy.locked("privacy.offline") && !policy.locked("privacy.crash_reports"));
        assert!(policy.managed());
    }

    #[test]
    fn a_rule_is_understood_in_any_case_and_a_mistyped_one_is_not_guessed() {
        let rules = |key: &str, value: Value| {
            let mut c = Config::default();
            Policy::from_map(BTreeMap::from([(key.to_string(), value)])).apply(&mut c);
            c
        };
        assert_eq!(rules("recording.start_mode", "manual ".into()).recording.start_mode, "Manual");
        assert_eq!(rules("recording.start_mode", "Never".into()).recording.start_mode, "Ask");
        assert_eq!(rules("recording.keep_audio_days", "-1".into()).recording.keep_audio_days, -1);
        assert_eq!(rules("recording.disabled_apps", vec!["Zoom", "3CX"].into()).recording.disabled_apps, ["Zoom", "3CX"]);
        assert_eq!(rules("general.name", Value::Null).general.name, "");
        // "on" is no "off", and a word nobody knows is neither: the rule does not count, and `--policy` says so.
        for (word, on) in [("on", true), ("true ", true), ("Ja", true), ("off", false), ("nein", false)] {
            assert_eq!(rules("privacy.offline", word.into()).privacy.offline, on, "{word}");
            assert_eq!(rules("updates.auto", word.into()).updates.auto, on, "{word}");
        }
        assert!(lay(&serde_json::to_value(Config::default()).unwrap(), "privacy.offline", &"perhaps".into()).is_err());
        let home = std::env::var("PATH").unwrap();
        assert_eq!(rules("general.notes_folder", r"%PATH%\Notes".into()).general.notes_folder, format!(r"{home}\Notes"));
        assert_eq!(rules("general.notes_folder", "%no such%".into()).general.notes_folder, "%no such%");
    }

    /// The templates, the settings and the admin guide in both languages name the same things.
    #[test]
    fn the_templates_fit_the_settings_and_the_guide() {
        let find = |pattern: &str, text: &str| -> Vec<String> { regex::Regex::new(pattern).unwrap().captures_iter(text).map(|c| c[1].to_string()).collect() };
        let sorted = |mut all: Vec<String>| {
            all.sort();
            all.dedup();
            all
        };
        let admx = TEMPLATES[0].1;
        let tree = serde_json::to_value(Config::default()).unwrap();
        for policy in admx.split("<policy ").skip(1) {
            let key = &find("valueName=\"([^\"]+)\"", policy)[0];
            let there = tree.pointer(&format!("/{}", key.replace('.', "/"))).unwrap_or_else(|| panic!("no setting {key}"));
            let words = find("<string>([^<]+)</string>", policy);
            let fits = match there {
                Value::Bool(_) => policy.contains("<enabledValue>"),
                Value::Array(_) => policy.contains("<multiText "),
                Value::Number(_) => policy.contains("<decimal id") || !words.is_empty(),
                _ => policy.contains("<text ") || !words.is_empty(),
            };
            assert!(fits, "{key} has another kind of value");
            for word in &words {
                lay(&tree, key, &Value::from(word.as_str())).unwrap_or_else(|e| panic!("{key} = {word}: {e}"));
            }
            if !choices(key).is_empty() {
                // The templates are for Windows; a Mac has one speech model more.
                assert_eq!(sorted(words), sorted(choices(key).into_iter().filter(|w| *w != "cohere-nano").map(String::from).collect()), "{key}");
            }
        }
        for (name, adml) in &TEMPLATES[1..] {
            assert_eq!(sorted(find(r"\$\(string\.([^)]+)\)", admx)), sorted(find("<string id=\"([^\"]+)\"", adml)), "{name}");
            assert_eq!(sorted(find(r"\$\(presentation\.([^)]+)\)", admx)), sorted(find("<presentation id=\"([^\"]+)\"", adml)), "{name}");
            assert_eq!(sorted(find("<(?:enum|text|decimal|multiText) id=\"([^\"]+)\"", admx)), sorted(find("refId=\"([^\"]+)\"", adml)), "{name}");
        }
        for guide in [include_str!("../../../site/pages/deploy.en.md"), include_str!("../../../site/pages/deploy.de.md")] {
            let table: String = guide.lines().filter(|l| l.starts_with("| `")).filter_map(|l| l.split('|').nth(1)).collect();
            let settings = find("`((?:recording|transcription|summary|privacy|updates|general)\\.[a-z_]+)`", &table);
            assert_eq!(sorted(settings), sorted(find("valueName=\"([^\"]+)\"", admx)));
        }
    }
}
