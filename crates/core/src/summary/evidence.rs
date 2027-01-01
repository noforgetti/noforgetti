//! Where in the call something was said. A model names a time for every point it writes, and small ones get it wrong or make
//! it up; so the words of the point are looked up in the transcript, and only a place that fits is kept.

use super::ask::{self, Turn};
use regex::Regex;
use std::sync::LazyLock;

/// The transcript, prepared for looking things up.
pub(super) struct Said {
    pub turns: Vec<Turn>,
    words: Vec<Vec<String>>,
    /// The points are in another language than the call, so their words are not in it.
    translated: bool,
}

/// "[02:30]", "[00:02:30]", "[02:30, 03:10]" at the end of a point.
static TIME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]*[\[(]\s*(\d{1,2}(?::\d{2}){1,2})(?:\s*(?:[,;/–-]|und|and|bis|to)\s*\d{1,2}(?::\d{2}){1,2})*\s*[\])][ \t]*([.!?]?)[ \t]*$").unwrap());

/// "- [02:30] The hardware costs …": some answers begin with the time, as the transcript does.
static TIME_FIRST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\s*[-*+]\s+(?:\[[ xX]\]\s+)?)\[(\d{1,2}(?::\d{2}){1,2})\]\s*[:|–-]?\s*").unwrap());

/// Words too common to say where something was said.
const COMMON: &str = " aber alle also auch auf aus bei beim bis damit dann das dass dem den der des die dies diese dieser doch durch ein eine einem einen einer eines etwas für gibt hat hatte ich ihr ihm ihn im in ist jetzt kann kein keine mal man mehr mit nach nicht noch nur oder ohne schon sein seine sich sie sind so soll über um und uns von vor war was weil wenn wer werden wie wir wird wurde wurden zu zum zur \
    about after all also and any are because been but can could did does for from get had has have her him his how into its just more not now off one only our out she should some than that the their them then there they this too was were what when which who will with would you your ";

pub(super) fn words(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut out: Vec<String> = Vec::new();
    for word in lower.split(|c: char| !(c.is_alphanumeric() || c == '.' || c == ',')) {
        // "4.800" and "4,800" are 4800, "3,6" and "3.6" the same number.
        let word = word.trim_matches(['.', ',']);
        if word.starts_with(|c: char| c.is_ascii_digit()) {
            out.push(word.chars().filter(|c| c.is_alphanumeric()).collect());
        } else {
            out.extend(word.split(['.', ',']).filter(|w| !w.is_empty()).map(str::to_string));
        }
    }
    out
}

/// Those that say something: numbers, and longer words that are not in every sentence.
fn telling(text: &str) -> Vec<String> {
    let mut found: Vec<String> = words(text).into_iter().filter(|w| w.starts_with(|c: char| c.is_ascii_digit()) || w.chars().count() > 3 && !COMMON.contains(&format!(" {w} "))).collect();
    found.sort();
    found.dedup();
    found
}

/// The same word, or the same with another ending ("Zugang", "Zugänge" no; "Angebot", "Angebots" yes).
fn same(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    if a.starts_with(|c: char| c.is_ascii_digit()) || b.starts_with(|c: char| c.is_ascii_digit()) {
        return false;
    }
    let shared = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let (a, b) = (a.chars().count(), b.chars().count());
    shared >= 5 && shared + 3 >= a.max(b)
}

/// How much two points have in common, from 0 to 1.
pub(super) fn alike(a: &str, b: &str) -> f32 {
    let (a, b) = (telling(a), telling(b));
    let shared = a.iter().filter(|w| b.iter().any(|v| same(w, v))).count();
    if a.is_empty() || b.is_empty() { 0.0 } else { shared as f32 / (a.len() + b.len() - shared) as f32 }
}

/// How many of the telling words of two points are in both, and how many the shorter one has.
pub(super) fn in_both(a: &str, b: &str) -> (usize, usize) {
    let (a, b) = (telling(a), telling(b));
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    (short.iter().filter(|w| long.iter().any(|v| same(w, v))).count(), short.len())
}

fn seconds(clock: &str) -> Option<u32> {
    clock.split(':').try_fold(0u32, |sum, part| Some(sum * 60 + part.parse::<u32>().ok()?))
}

/// "02:30", and "1:02:30" once the call is longer than an hour.
fn short(clock: &str) -> Option<String> {
    let s = seconds(clock)?;
    Some(if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) })
}

impl Said {
    pub fn new(note: &str) -> Self {
        let turns = ask::turns(note);
        let words = turns.iter().map(|t| words(&t.text)).collect();
        Self { turns, words, translated: false }
    }

    fn in_another_language(&self, summary: &str) -> bool {
        let language = |text: &str| whatlang::detect(text).filter(|l| l.is_reliable()).map(|l| l.lang());
        let call: String = self.turns.iter().flat_map(|t| [t.text.as_str(), "\n"]).collect::<String>().chars().take(20_000).collect();
        matches!((language(&call), language(summary)), (Some(call), Some(summary)) if call != summary)
    }

    /// The turn `time` belongs to.
    fn at(&self, time: &str) -> Option<usize> {
        let wanted = seconds(time)?;
        self.turns.iter().rposition(|t| seconds(&t.time).is_some_and(|s| s <= wanted)).filter(|_| self.turns.last().and_then(|t| seconds(&t.time)).is_some_and(|last| wanted <= last + 600))
    }

    /// When a turn was said, as a summary writes it; None in a note without times.
    pub fn time(&self, i: usize) -> Option<String> {
        short(&self.turns[i].time)
    }

    /// How a turn is named to the model: its time, or its number in a note without times.
    pub fn name(&self, i: usize) -> String {
        self.time(i).unwrap_or_else(|| (i + 1).to_string())
    }

    /// Where `point` was said: at the time that was named if its words are there or right beside it, else where they are. In
    /// another language nothing but names and numbers can be found again, and the time that was named has to do.
    fn place(&self, point: &str, named: Option<&str>) -> Option<usize> {
        let point = telling(point);
        let score = |i: usize| {
            point.iter().filter(|w| self.words[i].iter().any(|v| same(w, v))).map(|w| if w.starts_with(|c: char| c.is_ascii_digit()) { 2.0 } else { 1.0 }).sum::<f32>()
        };
        if let Some(i) = named.and_then(|time| self.at(time)) {
            // Rounded, or the question before the answer.
            let near = (i.saturating_sub(1)..(i + 2).min(self.turns.len())).map(|n| (n, score(n) + if n == i { 0.5 } else { 0.0 })).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
            if let Some((n, s)) = near.filter(|(n, s)| *s >= 2.0 || *s >= 1.0 && (point.len() <= 3 || telling(&self.turns[*n].text).len() <= 3)) {
                return (s > 0.0).then_some(n);
            }
            if self.translated {
                return Some(i);
            }
        }
        let (i, s) = (0..self.turns.len()).map(|i| (i, score(i))).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))?;
        (s >= 3.0).then_some(i)
    }

    /// A line of a summary with the time at which it was said, in the note's own way of writing it. Without one when no
    /// place fits.
    pub fn with_time(&self, line: &str) -> String {
        let first = TIME_FIRST.captures(line).map(|found| (format!("{}{}", &found[1], &line[found[0].len()..]), found[2].to_string()));
        let (line, first) = first.as_ref().map_or((line, None), |(rest, time)| (rest.as_str(), Some(time.clone())));
        let (bare, last) = split(line);
        let named = first.or(last);
        if bare.trim_start_matches(|c: char| !c.is_alphanumeric()).is_empty() {
            return line.to_string();
        }
        match self.place(bare, named.as_deref()).and_then(|i| short(&self.turns[i].time)) {
            Some(time) => format!("{bare} [{time}]"),
            None => bare.to_string(),
        }
    }
}

/// A line without the time at its end, and that time.
fn split(line: &str) -> (&str, Option<String>) {
    match TIME.captures(line) {
        Some(found) => (line[..found.get(0).unwrap().start()].trim_end(), Some(found[1].to_string())),
        None => (line.trim_end(), None),
    }
}

/// Seconds and bytes of the time at the end of a line of a summary, for a link to that place.
pub fn time_at_end(line: &str) -> Option<(std::ops::Range<usize>, u32)> {
    let found = TIME.captures(line)?;
    let whole = found.get(0)?;
    let start = whole.start() + whole.as_str().len() - whole.as_str().trim_start().len();
    Some((start..start + whole.as_str().trim().trim_end_matches(['.', '!', '?']).len(), seconds(&found[1])?))
}

/// What a link to a place in the call begins with.
const PLACE: &str = "#at-";

/// A summary whose times are links, for the window. Only the ends of lines change.
pub fn with_links(summary: &str) -> String {
    summary
        .split('\n')
        .map(|line| match time_at_end(line) {
            Some((at, seconds)) => format!("{}[{}]({PLACE}{seconds}){}", &line[..at.start], &line[at.start + 1..at.end - 1], &line[at.end..]),
            None => line.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The second a link of `with_links` leads to.
pub fn place_of(link: &str) -> Option<u32> {
    link.strip_prefix(PLACE)?.parse().ok()
}

/// The place in `summary` that `at` is in `with_links(summary)`; both before the end of the line.
pub fn without_links(summary: &str, linked: &str, at: std::ops::Range<usize>) -> Option<std::ops::Range<usize>> {
    let start_of = |text: &str, line: usize| text.split_inclusive('\n').take(line).map(str::len).sum::<usize>();
    let line = linked.get(..at.start)?.matches('\n').count();
    let moved = start_of(linked, line) as isize - start_of(summary, line) as isize;
    Some(at.start.checked_add_signed(-moved)?..at.end.checked_add_signed(-moved)?)
}

/// A summary without the times at the ends of its lines, for a mail or a document that comes without the transcript.
pub fn without_times(summary: &str) -> String {
    summary.split('\n').map(|line| if line.trim_start().starts_with(['-', '*', '+']) { split(line).0 } else { line }).collect::<Vec<_>>().join("\n")
}

/// Every point of a finished summary with the time at which it was said.
pub(super) fn with_times(summary: &str, note: &str) -> String {
    let mut said = Said::new(note);
    said.translated = said.in_another_language(summary);
    let mut out: Vec<String> = Vec::new();
    for line in summary.split('\n') {
        let point = line.trim_start().strip_prefix(['-', '*', '+']).is_some_and(|rest| rest.starts_with([' ', '\t']));
        out.push(if point { said.with_time(line) } else { split(line).0.to_string() });
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "# Angebot\n\n## Transkript\n\n**[00:00:03] Ich:** Guten Morgen zusammen.\n**[00:01:00] Mia:** Ich komme dann auf 4.800 Euro für die Hardware, die Einrichtung schaffen wir in zwei Tagen.\n\
        **[00:02:30] Ich:** Dann mache ich das Angebot bis Mittwoch fertig.\n**[00:04:06] Mia:** Alles klar, ich verschicke die Einladung dafür heute noch.\n**[01:04:27] Teilnehmer 2:** Dann bis Montagabend.\n";

    #[test]
    fn a_point_gets_the_time_at_which_it_was_said() {
        let said = Said::new(NOTE);
        assert_eq!(said.with_time("- Die Hardware kostet 4800 Euro. [01:00]"), "- Die Hardware kostet 4800 Euro. [01:00]");
        assert_eq!(said.with_time("- Die Hardware kostet 4.800 Euro, Einrichtung zwei Tage [00:03:55]."), "- Die Hardware kostet 4.800 Euro, Einrichtung zwei Tage [01:00]", "said somewhere else");
        assert_eq!(said.with_time("- [ ] Ich: Angebot fertig machen (bis Mittwoch) [02:30, 04:06]"), "- [ ] Ich: Angebot fertig machen (bis Mittwoch) [02:30]");
        assert_eq!(said.with_time("- Die Sonne scheint auf Mallorca. [02:30]"), "- Die Sonne scheint auf Mallorca.", "nobody said that");
        assert_eq!(said.with_time("- Teilnehmer 2 schafft es bis Montagabend. [1:04:27]"), "- Teilnehmer 2 schafft es bis Montagabend. [1:04:27]");
        assert_eq!(said.with_time("- [1:04:27] Teilnehmer 2 schafft es bis Montagabend."), "- Teilnehmer 2 schafft es bis Montagabend. [1:04:27]", "the time belongs at the end");
        assert_eq!(said.with_time("- [ ] [02:30] Ich: Angebot fertig machen [04:06]"), "- [ ] Ich: Angebot fertig machen [02:30]");
        assert_eq!(said.with_time("- Es wurde um 10:30 (Uhrzeit) geredet"), "- Es wurde um 10:30 (Uhrzeit) geredet");
    }

    #[test]
    fn a_note_in_another_language_keeps_the_times() {
        let call = "## Transcript\n\n**[00:00:03] Me:** Good morning everybody, so today we are going to talk about the new remote control that we want to design.\n\
            **[00:01:20] Participant 1:** It should be original and trendy, and of course user friendly, also for older people and for children.\n\
            **[00:02:39] Me:** The selling price will be twenty-five Euros, and we would like to make a profit of 50 million in the first year.\n";
        let german = "#### Projekt\n- Die Fernbedienung soll auch für ältere Menschen und für Kinder leicht zu bedienen sein. [01:20]\n- Im ersten Jahr will das Unternehmen einen Gewinn von 50 Millionen machen. [02:39]\n- Das Team trifft sich danach noch einmal und bespricht die Entwürfe. [47:11]";
        assert_eq!(with_times(german, call), german.replace(" [47:11]", ""), "a time that is not in the call helps nobody");
        let english = "- The new device has to be easy to use, whatever the age of the people who buy it in the shops. [02:39]";
        assert_eq!(with_times(english, call), english.replace(" [02:39]", ""), "in the same language the words can be looked up");
    }

    #[test]
    fn times_come_and_go() {
        let summary = "### Aufgaben\n- [ ] Mia: Einladung verschicken [04:06]\n- [x] Termin um 10:30\nEin Satz [02:30]";
        assert_eq!(without_times(summary), "### Aufgaben\n- [ ] Mia: Einladung verschicken\n- [x] Termin um 10:30\nEin Satz [02:30]");
        let line = "- [ ] Mia: Einladung verschicken [1:04:06]";
        let (at, seconds) = time_at_end(line).unwrap();
        assert_eq!((&line[at], seconds), ("[1:04:06]", 3846));
        assert!(time_at_end("- nichts").is_none());
        let linked = with_links(summary);
        assert_eq!(linked, "### Aufgaben\n- [ ] Mia: Einladung verschicken [04:06](#at-246)\n- [x] Termin um 10:30\nEin Satz [02:30](#at-150)");
        assert_eq!((place_of("#at-246"), place_of("https://example.org")), (Some(246), None));
        let box_of = |text: &str| { let at = text.find("[x]").unwrap(); at..at + 3 };
        assert_eq!(without_links(summary, &linked, box_of(&linked)), Some(box_of(summary)));
        assert!(alike("Zugänge für Behrend anlegen (bis Donnerstag)", "Zugänge für Behrend anlegen (bis Montagabend)") >= 0.6);
        assert!(alike("Angebot für Lindner", "Einladung zum Kickoff") < 0.1);
    }
}
