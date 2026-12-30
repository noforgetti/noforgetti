//! A Zoom call. A tile says the name and whether the person is muted, and in its newer versions no longer who speaks: but
//! whoever begins to speak goes to the end of the list of tiles, and in the speaker view the large tile changes its name.

use super::{Kind, Look, Node, Person, clean_name, muted, walk};

/// The window of a call: its id on the Mac, its class on Windows. Both are the same in every language.
const WINDOW: &str = "zm.meeting.window.main";
pub const WINDOW_CLASSES: [&str; 3] = ["ConfMultiTabContentWndClass", "ZPContentViewWndClass", "ZPFloatVideoWndClass"];
/// The small one that stays when the user shares their screen.
const SMALL: &str = "zoom floating video window";
/// A tile on Windows.
const TILE: &str = "VideoRenderWndClass";
/// What follows the name on a tile. In a German Zoom some of it stays English.
const SOUND: [&str; 8] = ["computer audio", "telephone", "phone audio", "no audio connected", "bei computeraudio", "kein audio angeschlossen", "telefonton", "stummschaltung des telefons"];
/// The smallest window only has a line of text with whoever speaks.
const TALKING: [&str; 3] = ["Talking: ", "Sprechen: ", "Es spricht: "];

pub(super) fn look(window: &Node) -> Option<Look> {
    let mut found = Look { by_order: true, ..Look::default() };
    let mut in_call = window.id == WINDOW || window.name == SMALL || WINDOW_CLASSES.iter().any(|c| window.has(c));
    let (mut large, mut count, mut talking) = (Vec::<Person>::new(), None, None);
    walk(window, false, &mut |node, _| {
        if node.kind == Kind::Button && node.id == "audio" {
            in_call = true;
            found.muted = muted(&node.name);
        } else if node.kind == Kind::Button && let Some(says) = currently(&node.name) {
            found.muted = Some(says);
        } else if node.id == "participant" {
            count = last_number(&node.name);
        } else if node.kind == Kind::Text && let Some(name) = TALKING.iter().find_map(|w| node.name.strip_prefix(w)) {
            talking = clean_name(name);
        } else if let Some(label) = tile(node) {
            in_call = true;
            match person(node, label) {
                Some(person) if person.big => large.push(person),
                Some(person) => match found.people.iter_mut().find(|p| p.name == person.name) {
                    Some(known) => known.speaking |= person.speaking,
                    None => found.people.push(person),
                },
                None => found.more = true,
            }
        }
    });
    // The large tile mostly repeats one of the small ones, which keep their order.
    let one_large = large.len() == 1;
    for person in large {
        match found.people.iter_mut().find(|p| p.name == person.name) {
            Some(known) => (known.big, known.speaking) = (one_large, known.speaking || person.speaking),
            None => found.people.push(Person { big: one_large, ..person }),
        }
    }
    if found.people.is_empty() && let Some(name) = talking {
        (in_call, found.more) = (true, true);
        found.people.push(Person { name, speaking: true, ..Person::default() });
    }
    found.more |= match count {
        Some(all) => all > found.people.len(),
        None => one_large || window.name == SMALL,
    };
    in_call.then_some(found)
}

/// Where the name ends in the label of a tile; None when it is none.
fn tile(node: &Node) -> Option<usize> {
    let on_windows = node.has(TILE);
    if !on_windows && node.kind != Kind::Tab {
        return None;
    }
    // The first button inside carries nothing but the name, which may hold commas itself.
    let button = node.kids.iter().find(|k| k.kind == Kind::Button).map(|k| k.name.trim()).filter(|n| !n.is_empty() && node.name.starts_with(n) && node.name[n.len()..].trim_start().starts_with(','));
    let lower = node.name.to_lowercase();
    // Upper and lower case may differ in length in a few languages; then the button has to do.
    let sound = SOUND.iter().filter_map(|w| lower.find(&format!(", {w}")).or_else(|| lower.find(&format!(",{w}")))).min().filter(|at| node.name.is_char_boundary(*at) && lower.len() == node.name.len());
    match (button, sound) {
        (Some(name), Some(_)) => Some(name.len()),
        (None, Some(at)) => Some(at),
        // In a language not known here: name, sound, picture. Other tabs ("Mia's screen, selected") say less.
        (Some(name), None) if node.name[name.len()..].matches(',').count() >= 2 => Some(name.len()),
        _ => None,
    }
}

/// What a tile says behind the name, for `outline`.
pub(super) fn state(node: &Node) -> Option<&str> {
    tile(node).map(|end| &node.name[end..])
}

fn person(node: &Node, end: usize) -> Option<Person> {
    let (name, state) = (&node.name[..end], node.name[end..].to_lowercase());
    let says = |words: &[&str]| words.iter().any(|w| state.contains(w));
    let role = name.to_lowercase();
    let me = ["(me)", ", me)", "(ich)", ", ich)"].iter().any(|w| role.contains(w));
    let muted = if says(&["unmuted", " deaktiviert"]) {
        Some(false)
    } else if says(&["muted", " aktiviert", "ausgeschaltet", "no audio connected", "kein audio angeschlossen"]) {
        Some(true)
    } else {
        None
    };
    // "Dr. Mia Schulz | Head of Something | Contoso, Berlin": the part people call her by.
    let name = clean_name(name).or_else(|| clean_name(name.split(',').next()?))?;
    // A device that nobody gave a name.
    if ["iphone", "ipad", "zoom user", "zoom-benutzer", "android"].contains(&name.to_lowercase().as_str()) {
        return None;
    }
    Some(Person { name, speaking: says(&["active speaker", "aktiver sprecher"]), me, muted, big: !says(&["video"]) })
}

/// What the microphone's button says is the case on Windows ("Mute, currently unmuted, Alt+A"). What it offers stands in
/// it, too, so `muted` would read it the wrong way round.
fn currently(button: &str) -> Option<bool> {
    let text = button.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if says(&["currently muted", "zurzeit stummgeschaltet"]) {
        Some(true)
    } else if says(&["currently unmuted", "zurzeit stummschaltung aufgehoben"]) {
        Some(false)
    } else {
        None
    }
}

/// "Open participants panel, closed, 3 participants".
fn last_number(text: &str) -> Option<usize> {
    text.split(|c: char| !c.is_ascii_digit()).rfind(|n| !n.is_empty())?.parse().ok()
}

/// Watches the tiles from one look to the next. Only a movement that was seen says who speaks: who stands last when the
/// window is found may have been silent for an hour.
#[derive(Default)]
pub(super) struct Order {
    tiles: Vec<String>,
    large: Option<String>,
    speaker: Option<String>,
    /// This version of Zoom says it in words.
    in_words: bool,
}

impl Order {
    pub fn mark(&mut self, look: &mut Look) {
        self.in_words |= look.people.iter().any(|p| p.speaking);
        if !look.by_order || self.in_words {
            return;
        }
        let tiles: Vec<String> = look.people.iter().map(|p| p.name.clone()).collect();
        let large = look.people.iter().find(|p| p.big).map(|p| p.name.clone());
        let moved = to_the_end(&self.tiles, &tiles);
        let grown = large.clone().filter(|name| self.large.as_ref().is_some_and(|before| before != name));
        self.speaker = match (moved, grown) {
            (Some(a), Some(b)) if a != b => None,
            (None, None) if same_people(&self.tiles, &tiles) && self.tiles != tiles => None,
            (moved, grown) => moved.or(grown).or(self.speaker.take()),
        };
        (self.tiles, self.large) = (tiles, large);
        let speaking = self.speaker.as_ref().and_then(|name| look.people.iter().position(|p| p.name == *name && p.muted != Some(true)));
        match speaking {
            Some(i) => look.people[i].speaking = true,
            None => only_voice(look),
        }
    }
}

fn same_people(before: &[String], now: &[String]) -> bool {
    before.len() == now.len() && before.iter().all(|name| now.contains(name))
}

/// Whose tile went to the end while all the others stayed in their order.
fn to_the_end(before: &[String], now: &[String]) -> Option<String> {
    let last = now.last()?;
    if !same_people(before, now) || before.last() == Some(last) {
        return None;
    }
    before.iter().filter(|name| *name != last).eq(&now[..now.len() - 1]).then(|| last.clone())
}

/// When everybody else is muted, only one person can be heard.
fn only_voice(look: &mut Look) {
    let others = || look.people.iter().filter(|p| !p.me);
    if look.more || others().count() < 2 || others().count() == look.people.len() || others().any(|p| p.muted.is_none()) {
        return;
    }
    let mut open = look.people.iter_mut().filter(|p| !p.me && p.muted == Some(false));
    if let (Some(person), None) = (open.next(), open.next()) {
        person.speaking = true;
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{class, node, with_id};
    use super::*;

    fn tile(name: &str, state: &str) -> Node {
        node(Kind::Tab, &format!("{name}, {state}"), vec![node(Kind::Button, name, vec![]), node(Kind::Button, "More", vec![])])
    }

    fn call(mic: &str, count: usize, mut inside: Vec<Node>) -> Node {
        inside.push(node(Kind::Tab, "Gallery view", vec![node(Kind::Button, "Gallery view", vec![])]));
        inside.push(with_id("audio", mic));
        inside.push(with_id("participant", &format!("Open participants panel, closed, {count} participants")));
        Node { id: WINDOW.into(), kids: inside, ..Node::default() }
    }

    fn seen(look: &Look) -> Vec<(&str, bool, Option<bool>)> {
        look.people.iter().map(|p| (p.name.as_str(), p.speaking, p.muted)).collect()
    }

    const ON: &str = "Computer audio unmuted, Video on";
    const OFF: &str = "Computer audio muted, Video off";

    #[test]
    fn a_zoom_window_on_the_mac_in_english_and_german() {
        let now = look(&call("Unmute my audio", 3, vec![tile("Dana Fox, MD", ON), tile("Ben Vogt (Guest)", &format!("{OFF}, Reaction: Raise hand")), tile("Jan Holm", "No audio connected, Video off")])).unwrap();
        assert_eq!(seen(&now), [("Dana Fox", false, Some(false)), ("Ben Vogt", false, Some(true)), ("Jan Holm", false, Some(true))]);
        assert!(now.muted == Some(true) && !now.more && now.by_order);

        let now = look(&call("Mein Audio stummschalten", 5, vec![tile("Mia Schulz", "Bei Computeraudio Stummschaltung deaktiviert, Video on"), tile("Ben Vogt", "Bei Computeraudio Stummschaltung aktiviert, Video off")])).unwrap();
        assert_eq!(seen(&now), [("Mia Schulz", false, Some(false)), ("Ben Vogt", false, Some(true))]);
        assert!(now.muted == Some(false) && now.more, "five are there, two are shown");
        assert_eq!(look(&call("Stummschaltung für Audio aufheben", 0, vec![])).unwrap().muted, Some(true));
        assert_eq!(look(&call("Join audio", 0, vec![])).unwrap().muted, None);

        // In a language not known here a tile still carries a name.
        let now = look(&call("", 1, vec![tile("Mia Schulz", "Son de l'ordinateur activé, Vidéo activée"), tile("Mia Schulz's screen", "selected")])).unwrap();
        assert_eq!(seen(&now), [("Mia Schulz", false, None)]);
        assert_eq!(look(&node(Kind::Other, "Zoom Workplace", vec![node(Kind::Tab, "Chat", vec![])])), None);
    }

    #[test]
    fn a_zoom_window_on_windows() {
        let tile = |label: &str| class(Kind::Other, label, "VideoRenderWndClass", vec![]);
        let video = class(Kind::Other, "", "VideoContainerWndClass", vec![tile("Mia Schulz | Head of Many Important Things | Contoso, MD, MPH, Computer audio unmuted,Video off"), tile("Sam Lee(Host, me), Computer audio muted,Video on,Hand raised"), tile("iPhone, Computer audio muted,Video off")]);
        let window = |mic: &str| class(Kind::Other, "Zoom Meeting", "ConfMultiTabContentWndClass", vec![video.clone(), node(Kind::Button, mic, vec![])]);
        let now = look(&window("Mute, currently unmuted, Alt+A")).unwrap();
        assert_eq!(seen(&now), [("Mia Schulz", false, Some(false)), ("Sam Lee", false, Some(true))]);
        assert!(now.people[1].me && !now.people[0].me && now.muted == Some(false) && now.more, "a phone without a name is somebody, too");
        assert_eq!(look(&window("Ton ein, zurzeit stummgeschaltet, Alt+A")).unwrap().muted, Some(true));
        assert_eq!(look(&window("Ton aus, zurzeit Stummschaltung aufgehoben, Alt+A")).unwrap().muted, Some(false));
    }

    #[test]
    fn the_smallest_window_names_whoever_talks() {
        let now = look(&node(Kind::Other, "", vec![node(Kind::Text, "Talking: Dana Fox", vec![])])).unwrap();
        assert!(now.more && now.people.len() == 1 && now.people[0].speaking && now.people[0].name == "Dana Fox");
        assert_eq!(look(&node(Kind::Other, "", vec![node(Kind::Text, "Sprechen: ", vec![])])), None);
    }

    fn speakers(looks: Vec<Vec<Node>>) -> Vec<Option<String>> {
        let mut order = Order::default();
        looks.into_iter().map(|tiles| {
            let mut now = look(&call("Mute my audio", tiles.len(), tiles)).unwrap();
            order.mark(&mut now);
            now.people.into_iter().find(|p| p.speaking).map(|p| p.name)
        }).collect()
    }

    #[test]
    fn whoever_begins_to_speak_goes_to_the_end() {
        let (a, b, c) = (tile("Ada", ON), tile("Ben", ON), tile("Cem", ON));
        let quiet = tile("Ada", OFF);
        let who = speakers(vec![
            vec![a.clone(), b.clone(), c.clone()],
            vec![b.clone(), c.clone(), a.clone()],
            vec![b.clone(), c.clone(), a.clone()],
            vec![b.clone(), a.clone(), c.clone()],
            // Somebody joins: that is no movement.
            vec![b.clone(), a.clone(), c.clone(), tile("Dana", ON)],
            vec![b.clone(), c.clone(), tile("Dana", ON), a.clone()],
            // Everything is sorted anew, which says nothing.
            vec![a.clone(), c.clone(), b.clone(), tile("Dana", ON)],
            vec![c.clone(), b.clone(), tile("Dana", ON), quiet],
        ]);
        let who: Vec<Option<&str>> = who.iter().map(|w| w.as_deref()).collect();
        assert_eq!(who, [None, Some("Ada"), Some("Ada"), Some("Cem"), Some("Cem"), Some("Ada"), None, None], "a muted person does not speak");
    }

    #[test]
    fn the_large_tile_takes_the_speakers_name() {
        let large = |name: &str| tile(name, "Computer audio unmuted");
        let small = || vec![tile("Ada", ON), tile("Ben", ON), tile("Cem", ON)];
        let with = |name: &str| [vec![large(name)], small()].concat();
        assert_eq!(speakers(vec![with("Ada"), with("Ada"), with("Cem"), with("Cem")]), [None, None, Some("Cem".to_string()), Some("Cem".to_string())]);
    }

    #[test]
    fn an_older_zoom_says_it_in_words() {
        let looks = vec![vec![tile("Ada", ON), tile("Ben", &format!("{ON}, Active speaker"))], vec![tile("Ben", ON), tile("Ada", ON)]];
        assert_eq!(speakers(looks), [Some("Ben".to_string()), None], "then the order counts for nothing");
    }

    #[test]
    fn the_only_one_not_muted_is_the_one_heard() {
        let me = Person { name: "Jan".into(), me: true, muted: Some(false), ..Person::default() };
        let other = |name: &str, muted| Person { name: name.into(), muted: Some(muted), ..Person::default() };
        let speaking = |people: Vec<Person>, more| {
            let mut now = Look { people, more, by_order: true, ..Look::default() };
            Order::default().mark(&mut now);
            now.people.iter().find(|p| p.speaking).map(|p| p.name.clone())
        };
        assert_eq!(speaking(vec![me.clone(), other("Ada", true), other("Ben", false)], false).as_deref(), Some("Ben"));
        assert_eq!(speaking(vec![me.clone(), other("Ada", true), other("Ben", false)], true), None);
        assert_eq!(speaking(vec![me, other("Ada", false), other("Ben", false)], false), None);
        assert_eq!(speaking(vec![other("Ada", true), other("Ben", false)], false), None, "Ben may be the user");
    }
}
