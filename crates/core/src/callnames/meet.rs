//! A Google Meet call in a browser. The page has no words for who is speaking, only classes, and those are the same in
//! every language. Google may rename them any day; then nobody is named, and nothing else breaks.

use super::{Kind, Look, Node, Person, clean_name, muted, walk};

const TILE: &str = "dkjMxf";
/// The user's own picture where it floats over the others.
const OWN_CORNER: &str = "aGWPv";
const NAME: &str = "XEazBc";
/// On the tile of whoever speaks or spoke last, and on the ring that only shows while they do.
const SPOKE: [&str; 2] = ["kssMZb", "BlxGDf"];
const RING: &str = "v5h6Xc";
/// Only in the user's own tile.
const OWN: [&str; 3] = ["eQJ1qd", "Gt2yUd", "Gv1mTb-PVLJEc"];
const MICROPHONE_OFF: &str = "FTMc0c";

struct Tile {
    person: Person,
    ring: bool,
    /// Buttons that carry the person's name: pin, mute and more for everybody else, fewer for the user.
    buttons: usize,
}

/// None without a single tile: the page before joining and the one after leaving have none.
pub(super) fn look(window: &Node) -> Option<Look> {
    let (mut found, mut tiles) = (Look::default(), Vec::new());
    read(page(window).unwrap_or(window), false, &mut found, &mut tiles);
    if tiles.is_empty() {
        return None;
    }
    let ring = tiles.iter().any(|t| t.ring);
    let own = own_by_buttons(&tiles);
    for (i, Tile { mut person, ring: rings, .. }) in tiles.into_iter().enumerate() {
        // The tile keeps the mark of whoever spoke last; where a ring is shown, the ring decides.
        person.speaking = if ring { rings } else { person.speaking };
        person.me |= own == Some(i);
        match found.people.iter_mut().find(|p| p.name == person.name) {
            // Somebody who presents has a second tile.
            Some(known) => (known.speaking, known.me) = (known.speaking || person.speaking, known.me || person.me),
            None => found.people.push(person),
        }
    }
    Some(found)
}

/// The page of the call: a browser window also holds its own buttons, and sometimes other pages.
fn page(node: &Node) -> Option<&Node> {
    if node.kind == Kind::Page && super::App::in_browser(&node.name) == Some(super::App::Meet) {
        return Some(node);
    }
    node.kids.iter().find_map(page)
}

fn read(node: &Node, own: bool, found: &mut Look, tiles: &mut Vec<Tile>) {
    let own = own || node.has(OWN_CORNER);
    if node.has(TILE) || node.has(OWN_CORNER) && !inside(node, TILE) && inside(node, NAME) {
        match tile(node, own) {
            Some(tile) => tiles.push(tile),
            None => found.more = true,
        }
        return;
    }
    // The microphone's own button in the bar: its shortcut is the letter D everywhere. The buttons on the tiles
    // ("Mute Mia's microphone") are about somebody else.
    if node.kind == Kind::Button {
        let name = node.name.to_lowercase();
        if name.contains("+ d)") || ["turn on mic", "turn off mic", "mikrofon"].iter().any(|w| name.starts_with(w)) {
            found.muted = found.muted.or(muted(&name));
        }
    }
    node.kids.iter().for_each(|kid| read(kid, own, found, tiles));
}

fn inside(node: &Node, class: &str) -> bool {
    node.kids.iter().any(|kid| kid.has(class) || inside(kid, class))
}

fn tile(node: &Node, own: bool) -> Option<Tile> {
    let (mut name, mut speaking, mut ring, mut me, mut off) = (None, false, false, own, false);
    walk(node, false, &mut |n, _| {
        if name.is_none() && n.has(NAME) {
            walk(n, false, &mut |t, _| {
                if name.is_none() && t.kind == Kind::Text && !t.name.trim().is_empty() {
                    name = Some(t.name.trim().to_string());
                }
            });
        }
        let spoke = SPOKE.iter().any(|c| n.has(c));
        speaking |= spoke;
        ring |= spoke && n.has(RING);
        me |= OWN.iter().any(|c| n.has(c));
        off |= n.has(MICROPHONE_OFF);
    });
    let raw = name.or_else(|| on_a_button(node))?;
    let lower = raw.to_lowercase();
    me |= matches!(lower.as_str(), "you" | "du" | "sie" | "ich") || ["(you)", "(du)", "(sie)"].iter().any(|w| lower.contains(w));
    // What the user shows to the others is no person.
    if ["your presentation", "you're presenting", "deine präsentation", "ihre präsentation"].iter().any(|w| lower.starts_with(w)) {
        return None;
    }
    let mut buttons = 0;
    walk(node, false, &mut |n, _| buttons += usize::from(n.kind == Kind::Button && n.name.contains(&raw)));
    let person = Person { name: clean_name(&raw)?, speaking, me, muted: off.then_some(true), big: false };
    Some(Tile { person, ring, buttons })
}

/// The name where its frame is missing or called something else: the text that stands on one of the tile's buttons once more
/// ("More options for Mia Schulz").
fn on_a_button(tile: &Node) -> Option<String> {
    let (mut buttons, mut texts) = (Vec::new(), Vec::new());
    walk(tile, false, &mut |n, _| match n.kind {
        Kind::Button => buttons.push(n.name.clone()),
        Kind::Text if n.name.trim().chars().count() > 1 => texts.push(n.name.trim().to_string()),
        _ => {}
    });
    texts.into_iter().find(|text| buttons.iter().any(|b| b.contains(text.as_str())))
}

/// Among the others in the grid the user's own tile looks like any other, but it has fewer buttons: nobody pins or mutes
/// themselves there.
fn own_by_buttons(tiles: &[Tile]) -> Option<usize> {
    if tiles.len() < 2 || tiles.iter().any(|t| t.person.me) {
        return None;
    }
    let fewest = tiles.iter().map(|t| t.buttons).min()?;
    let mut own = (0..tiles.len()).filter(|i| tiles[*i].buttons == fewest);
    let first = own.next()?;
    (own.next().is_none() && fewest <= 1 && tiles.iter().enumerate().all(|(i, t)| i == first || t.buttons >= 2)).then_some(first)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{class, node};
    use super::*;

    /// As Chrome on a Mac hands it out, with the names made up.
    fn tile(name: &str, others: bool, tile_class: &str, ring: &str) -> Node {
        let mut inside = vec![class(Kind::Other, "", ring, vec![])];
        if others {
            inside.push(node(Kind::Button, &format!("Pin {name} to your main screen"), vec![]));
            inside.push(node(Kind::Button, &format!("Mute {name}'s microphone"), vec![]));
        }
        inside.push(node(Kind::Button, &format!("More options for {name}"), vec![]));
        inside.push(class(Kind::Other, "", "XEazBc adnwBd", vec![node(Kind::Other, "", vec![node(Kind::Text, name, vec![])])]));
        class(Kind::Other, "", &format!("dkjMxf i8wGAe iPFm3e {tile_class}"), vec![class(Kind::Other, "", "oZRSLe", inside)])
    }

    fn call(mic: &str, mut tiles: Vec<Node>) -> Node {
        tiles.push(class(Kind::Other, "", "aGWPv picrje", vec![]));
        tiles.push(node(Kind::Button, mic, vec![]));
        let page = node(Kind::Page, "Meet - abc-defg-hij", vec![class(Kind::Other, "", "axUSnc P9KVBf", tiles)]);
        let mail = node(Kind::Page, "Inbox", vec![tile("Labels", true, "", "")]);
        node(Kind::Other, "Meet - abc-defg-hij - Google Chrome", vec![node(Kind::Button, "Reload", vec![]), mail, page])
    }

    fn seen(look: &Look) -> Vec<(&str, bool, bool)> {
        look.people.iter().map(|p| (p.name.as_str(), p.speaking, p.me)).collect()
    }

    #[test]
    fn a_meet_grid_says_who_speaks_and_which_tile_is_mine() {
        let ring = "tC2Wod iPFm3e kssMZb v5h6Xc";
        let window = call("Turn on microphone (⌘ + d)", vec![tile("Mia Schulz", true, "kssMZb", ring), tile("Ben Vogt", true, "", "tC2Wod"), tile("Jan Holm", false, "", "tC2Wod")]);
        let now = look(&window).unwrap();
        assert_eq!(seen(&now), [("Mia Schulz", true, false), ("Ben Vogt", false, false), ("Jan Holm", false, true)]);
        assert_eq!(now.muted, Some(true));
        assert!(!now.more);

        // Ben begins while Mia's tile still says that she spoke last.
        let next = look(&call("Mikrofon deaktivieren (⌘ + d)", vec![tile("Mia Schulz", true, "kssMZb", "tC2Wod"), tile("Ben Vogt", true, "", ring), tile("Jan Holm", false, "", "")])).unwrap();
        assert_eq!(seen(&next)[..2], [("Mia Schulz", false, false), ("Ben Vogt", true, false)]);
        assert_eq!(next.muted, Some(false));
    }

    #[test]
    fn one_other_person_and_my_own_picture_in_the_corner() {
        let corner = class(Kind::Other, "", "aGWPv", vec![class(Kind::Other, "", "XEazBc", vec![node(Kind::Text, "Jan Holm", vec![])])]);
        let window = call("Turn off microphone (ctrl + d)", vec![tile("Mia Schulz (Presentation)", true, "kssMZb", "tC2Wod"), tile("Mia Schulz", true, "", ""), corner]);
        let now = look(&window).unwrap();
        assert_eq!(seen(&now), [("Mia Schulz", true, false), ("Jan Holm", false, true)]);
        assert_eq!(now.muted, Some(false));
    }

    #[test]
    fn a_name_without_its_frame_is_found_on_the_buttons() {
        let bare = |name: &str| class(Kind::Other, "", "dkjMxf", vec![node(Kind::Text, "12:04", vec![]), node(Kind::Text, name, vec![]), node(Kind::Button, &format!("Weitere Optionen für {name}"), vec![])]);
        let now = look(&call("", vec![bare("Mia Schulz"), class(Kind::Other, "", "dkjMxf", vec![node(Kind::Text, "Reframe", vec![])])])).unwrap();
        assert_eq!((seen(&now), now.more), (vec![("Mia Schulz", false, false)], true));
    }

    #[test]
    fn no_tile_no_call() {
        assert_eq!(look(&call("Turn off microphone (⌘ + d)", vec![])), None, "the page before joining");
        let nameless = class(Kind::Other, "", "dkjMxf", vec![]);
        assert_eq!(look(&call("", vec![nameless.clone()])), None);
        assert!(look(&call("", vec![nameless, tile("Mia Schulz", true, "", "")])).unwrap().more, "somebody is there who cannot be read");
    }
}
