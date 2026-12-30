//! A Teams call. Every tile is a menu item with its own label, and the frame around whoever speaks has a class of its own.

use super::{Kind, Look, Node, Person, clean_name, muted, walk};

/// The class Teams puts on the frame around whoever is speaking.
const SPEAKING: &str = "vdi-frame-occlusion";

/// The buttons to hang up and to mute; their ids are the same in every language.
pub(super) const BUTTONS: [&str; 2] = ["hangup-button", "microphone-button"];

/// None when the window shows no running call: only that one has the button to hang up.
pub(super) fn look(window: &Node) -> Option<Look> {
    let mut found = Look::default();
    let mut in_call = false;
    walk(window, false, &mut |node, in_bar| {
        if node.id == "hangup-button" {
            in_call = true;
        } else if node.id == "microphone-button" {
            found.muted = muted(&node.name);
        } else if node.kind == Kind::MenuItem
            && !in_bar
            && let Some(person) = tile(node)
            && !found.people.iter().any(|p| p.name == person.name)
        {
            found.people.push(person);
        }
    });
    in_call.then_some(found)
}

/// A person's tile: a menu item whose label starts with the name, which stands inside once more as its own text.
fn tile(node: &Node) -> Option<Person> {
    let mut inner = None;
    walk(node, false, &mut |n, _| {
        if inner.is_none() && n.kind == Kind::Text && n.name.trim().chars().count() > 1 && node.name.starts_with(n.name.trim()) {
            inner = Some(n.name.trim().to_string());
        }
    });
    let fields: Vec<&str> = node.name.split(',').map(str::trim).collect();
    // Without that text the first part of a longer label ("Mia Schulz, muted, context menu is available").
    let raw = inner.or_else(|| (fields.len() >= 3).then(|| fields[0].to_string()))?;
    let rest = node.name.get(raw.len()..).unwrap_or_default().to_lowercase();
    let me = ["(sie)", "(du)", "(you)", "(ich)", "(vous)", "(toi)", "(tú)", "(tu)", "(usted)", "(você)", "(jij)", "(ty)", "(dig)", "(deg)", "(sinä)", "(вы)", "(ви)"].iter().any(|w| node.name.to_lowercase().contains(w))
        || rest.split(',').any(|f| matches!(f.trim(), "ich" | "me" | "you" | "sie" | "du"));
    let speaking = node.kids.last().is_some_and(|k| k.has(SPEAKING));
    // Teams in other languages marks the user with other words; `follow` then knows them by their name.
    Some(Person { name: clean_name(&raw)?, speaking, me, ..Person::default() })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{node, with_id};
    use super::*;

    fn person(name: &str, label: &str, speaking: bool) -> Node {
        let frame = Node { class: if speaking { "ui-box vdi-frame-occlusion".into() } else { "ui-box".into() }, ..Node::default() };
        node(Kind::MenuItem, label, vec![node(Kind::Other, "", vec![node(Kind::Text, name, vec![])]), frame])
    }

    fn call(mic: &str, tiles: Vec<Node>) -> Node {
        let bar = node(Kind::Bar, "", vec![with_id("hangup-button", "Verlassen"), with_id("microphone-button", mic), node(Kind::MenuItem, "Mehr, Aktionen, Menü", vec![])]);
        node(Kind::Other, "Besprechung | Microsoft Teams", vec![bar, node(Kind::Other, "", tiles)])
    }

    #[test]
    fn a_teams_window_says_who_speaks_and_who_is_muted() {
        let window = call(
            "Stummschaltung aufheben (STRG+UMSCHALT+M)",
            vec![
                person("Mia Schulz (Extern)", "Mia Schulz (Extern), Video ist ein, Kontextmenü ist verfügbar", true),
                person("Ben Vogt", "Ben Vogt, stummgeschaltet, Kontextmenü ist verfügbar", false),
                person("Jan Holm", "Jan Holm, Ich, Kontextmenü ist verfügbar", false),
            ],
        );
        let seen = look(&window).unwrap();
        assert_eq!(seen.muted, Some(true));
        let people: Vec<(&str, bool, bool)> = seen.people.iter().map(|p| (p.name.as_str(), p.speaking, p.me)).collect();
        assert_eq!(people, [("Mia Schulz", true, false), ("Ben Vogt", false, false), ("Jan Holm", false, true)]);

        assert_eq!(look(&call("Mute (Ctrl+Shift+M)", vec![])).unwrap().muted, Some(false));
        assert_eq!(look(&call("Désactiver le micro", vec![])).unwrap().muted, None, "an unknown language is not guessed");
        assert_eq!(look(&node(Kind::Other, "Kalender | Microsoft Teams", vec![person("Mia", "Mia, a, b", true)])), None, "no call, no names");
    }
}
