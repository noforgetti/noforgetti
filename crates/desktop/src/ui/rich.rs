//! A piece of a note as one edits it: the words, and beside them what is bold, a heading or a link. The signs of Markdown
//! stay in the file. Pure text work, no UI, so it is tested here.

use regex::Regex;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::ops::Range;
use std::sync::LazyLock;

/// What a line of a list begins with. The field draws a dot and a box in their place.
pub const BULLET: &str = "• ";
pub const TODO: &str = "☐ ";
pub const DONE: &str = "☑ ";
/// The headings inside a section, whose own heading is on the second level.
pub const HEADING: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Heading(usize),
    Bold,
    Struck,
    Italic,
    Link(String),
    Code,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    /// Bytes of the text.
    pub range: Range<usize>,
    pub kind: Kind,
}

impl Mark {
    fn is_heading(&self) -> bool {
        matches!(self.kind, Kind::Heading(_))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rich {
    pub text: String,
    pub marks: Vec<Mark>,
}

/// What a line is in the file; it decides about the empty lines and the breaks between two of them.
#[derive(Clone, Copy, PartialEq)]
enum Line {
    Blank,
    Heading,
    List,
    /// A table, a quote, code: shown and kept as it is written.
    Raw,
    Words,
}

static HEADING_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,6})[ \t]+(.*?)(?:[ \t]+#+)?[ \t]*$").unwrap());
static LIST_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([ \t]*)[-*+][ \t]+(?:\[([ xX])\](?:[ \t]+|$))?(.*)$").unwrap());
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([ \t]*)(\d{1,9})([.)]) ").unwrap());
static RULE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[ \t]*(?:(?:-[ \t]*){3,}|(?:\*[ \t]*){3,}|(?:_[ \t]*){3,})$").unwrap());

impl Rich {
    pub fn read(markdown: &str) -> Self {
        let mut all = Rich::default();
        for (i, (line, _)) in read_lines(markdown).into_iter().enumerate() {
            if i > 0 {
                all.text.push('\n');
            }
            all.append(line);
        }
        all
    }

    /// As Markdown. Lines nobody touched stay as they were in `before`, to the letter.
    pub fn write(&self, before: &str) -> String {
        let mut known: HashMap<String, VecDeque<(Rich, String)>> = HashMap::new();
        for (line, markdown) in read_lines(before) {
            known.entry(line.text.clone()).or_default().push_back((line, markdown));
        }
        let mut out: Vec<String> = Vec::new();
        let mut last = (Line::Blank, true);
        let mut code = false;
        for range in self.lines() {
            let mut line = self.part(range);
            line.tidy(true);
            let edge = line.text.trim_start().starts_with("```");
            let found = known.get_mut(&line.text).and_then(|same| {
                let at = same.iter().position(|(old, _)| old.marks == line.marks)?;
                same.remove(at)
            });
            let what = if code || edge { Line::Raw } else { line.what() };
            // Below a heading the file has one empty line, whatever was typed.
            if (last.0, what) == (Line::Heading, Line::Blank) {
                continue;
            }
            let old = found.is_some();
            let markdown = found.map_or_else(|| match what {
                Line::Blank => String::new(),
                Line::Raw => line.text.clone(),
                _ => write_line(&line),
            }, |(_, markdown)| markdown);
            let both_old = old && last.1;
            let apart = match (last.0, what) {
                (_, Line::Blank) | (Line::Blank, _) => false,
                (Line::Heading, _) | (_, Line::Heading) => true,
                // They would go on with the point, the table or the quote.
                (Line::List, Line::Words) => !both_old,
                (Line::Raw, Line::Words) => !both_old && out.last().is_some_and(|above| above.trim_start().starts_with(['|', '>'])),
                _ => false,
            };
            if apart {
                out.push(String::new());
            } else if (last.0, what) == (Line::Words, Line::Words) && !both_old && let Some(above) = out.last_mut().filter(|above| !above.ends_with("  ") && !above.ends_with('\\')) {
                // Markdown would run the two together.
                above.push_str("  ");
            }
            out.push(markdown);
            last = (what, old);
            code ^= edge;
        }
        out.join("\n").trim_end().trim_start_matches('\n').to_string()
    }

    /// The lines, without their ends.
    pub fn lines(&self) -> impl Iterator<Item = Range<usize>> {
        self.text.split('\n').map(|line| {
            let at = line.as_ptr() as usize - self.text.as_ptr() as usize;
            at..at + line.len()
        })
    }

    pub fn line_at(&self, at: usize) -> Range<usize> {
        let start = self.text[..at].rfind('\n').map_or(0, |end| end + 1);
        start..self.text[at..].find('\n').map_or(self.text.len(), |end| at + end)
    }

    /// The lines a selection touches.
    fn lines_in(&self, selected: &Range<usize>) -> Vec<Range<usize>> {
        self.lines().filter(|line| line.start <= selected.end && line.end >= selected.start).collect()
    }

    fn part(&self, range: Range<usize>) -> Rich {
        let marks = self.marks.iter().filter(|mark| mark.range.start < range.end && mark.range.end > range.start || mark.range.is_empty() && mark.range == range);
        let marks = marks.map(|mark| Mark { range: mark.range.start.max(range.start) - range.start..mark.range.end.min(range.end) - range.start, kind: mark.kind.clone() });
        Rich { marks: marks.collect(), text: self.text[range].to_string() }
    }

    fn append(&mut self, other: Rich) {
        let at = self.text.len();
        self.text.push_str(&other.text);
        self.marks.extend(other.marks.into_iter().map(|mark| Mark { range: mark.range.start + at..mark.range.end + at, kind: mark.kind }));
    }

    /// What the one line this is begins with, and where its words start.
    fn sign(&self) -> (Option<&'static str>, usize) {
        let indent = self.text.len() - self.text.trim_start_matches([' ', '\t']).len();
        let sign = [BULLET, TODO, DONE].into_iter().find(|sign| self.text[indent..].starts_with(sign));
        (sign, indent + sign.map_or(0, str::len))
    }

    fn what(&self) -> Line {
        let words = self.text.trim_start();
        if words.is_empty() {
            Line::Blank
        } else if self.marks.iter().any(Mark::is_heading) {
            Line::Heading
        } else if words.starts_with(['|', '>']) || words.starts_with("```") || RULE.is_match(words) {
            Line::Raw
        } else if self.sign().0.is_some() || LIST_LINE.is_match(&self.text) || NUMBERED.is_match(&self.text) {
            Line::List
        } else {
            Line::Words
        }
    }

    /// Marks end with their line, touching ones become one, and a heading is its whole line. For the file, they also hug
    /// their words: with a space beside them, the signs would be no signs.
    fn tidy(&mut self, for_file: bool) {
        let mut all: Vec<Mark> = Vec::new();
        for line in self.lines() {
            let mut here = self.part(line.clone()).marks;
            let whole = 0..line.len();
            let words = &self.text[line.clone()];
            for mark in &mut here {
                if for_file && !mark.is_heading() {
                    let inside = &words[mark.range.clone()];
                    mark.range = mark.range.start + (inside.len() - inside.trim_start().len())..mark.range.end - (inside.len() - inside.trim_end().len());
                }
            }
            // A heading begins with its line; what was joined to the words of another line is one no longer.
            let heading = here.iter().find(|mark| mark.is_heading() && mark.range.start == 0).map(|mark| mark.kind.clone());
            here.retain(|mark| !mark.is_heading() && !mark.range.is_empty() && mark.range.start < mark.range.end);
            here.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.range.start.cmp(&b.range.start)));
            let mut joined: Vec<Mark> = Vec::new();
            for mark in here {
                match joined.last_mut().filter(|last| last.kind == mark.kind && mark.range.start <= last.range.end) {
                    Some(last) => last.range.end = last.range.end.max(mark.range.end),
                    None => joined.push(mark),
                }
            }
            joined.extend(heading.map(|kind| Mark { range: whole, kind }));
            // From the outside to the inside.
            joined.sort_by(|a, b| a.range.start.cmp(&b.range.start).then(b.range.end.cmp(&a.range.end)).then(a.kind.cmp(&b.kind)));
            all.extend(joined.into_iter().map(|mark| Mark { range: mark.range.start + line.start..mark.range.end + line.start, kind: mark.kind }));
        }
        self.marks = all;
    }

    /// Puts `with` in the place of `range`; what is bold stays on its words. `pen`: whether what is typed at the edge of
    /// something bold is bold, too, where the user has said so.
    pub fn splice(&mut self, range: Range<usize>, with: &str, pen: Option<bool>) {
        let new = range.start + with.len();
        let (cut, broken) = (!range.is_empty(), with.contains('\n'));
        let lines_gone = self.text[range.clone()].contains('\n');
        let moved = |at: usize| at - range.end + new;
        self.marks.retain_mut(|mark| {
            let Range { start, end } = mark.range.clone();
            if mark.is_heading() {
                // Its first letter says which line it is on.
                if start >= range.start && end <= range.end && lines_gone {
                    return false;
                }
                let first = if start > range.start && start < range.end {
                    return false;
                } else if start >= range.end && (start > range.start || with.ends_with('\n') || broken) {
                    moved(start)
                } else {
                    start.min(range.start)
                };
                let last = if end >= range.end { moved(end) } else { end.min(range.start) };
                mark.range = first..last.max(first);
                return true;
            }
            let first = if start < range.start || start == range.start && cut {
                start
            } else if start >= range.end {
                moved(start)
            } else {
                new
            };
            let goes_on = !broken && !with.starts_with(char::is_whitespace) && !matches!(mark.kind, Kind::Link(_));
            let last = if end > range.end || end == range.end && cut && start <= range.start {
                moved(end)
            } else if end == range.start && !cut && start < end && pen.unwrap_or(goes_on) {
                new
            } else {
                end.min(range.start).max(first)
            };
            mark.range = first..last;
            first < last
        });
        self.text.replace_range(range.clone(), with);
        // An empty heading still covers its line, so it is not lost here.
        for i in 0..self.marks.len() {
            if self.marks[i].is_heading() {
                let line = self.line_at(self.marks[i].range.start);
                if self.marks[i].range.start == line.start {
                    self.marks[i].range = line;
                }
            }
        }
        match pen {
            Some(true) => self.marks.push(Mark { range: range.start..new, kind: Kind::Bold }),
            Some(false) => self.cut_out(range.start..new, &Kind::Bold),
            None => {}
        }
        self.tidy(false);
    }

    /// The same for "**bold**" once its last star has been typed at `at`.
    pub fn take_stars(&mut self, at: usize) -> Option<usize> {
        static STARS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*([^\s*](?:[^*]*[^\s*])?)\*\*$").unwrap());
        let line = self.line_at(at).start;
        let words = STARS.captures(&self.text[line..at])?.get(1)?.range();
        let words = line + words.start..line + words.end;
        self.splice(words.end..at, "", Some(false));
        self.splice(words.start - 2..words.start, "", Some(false));
        let words = words.start - 2..words.end - 2;
        self.marks.push(Mark { range: words.clone(), kind: Kind::Bold });
        self.tidy(false);
        Some(words.end)
    }

    /// Puts another text with its marks in the place of `range`. Returns where it ends.
    pub fn insert(&mut self, range: Range<usize>, other: Rich) -> usize {
        self.splice(range.clone(), &other.text, Some(false));
        let marks = other.marks.into_iter().map(|mark| Mark {
            range: mark.range.start + range.start..mark.range.end + range.start,
            // The sections of the note have the larger ones.
            kind: if let Kind::Heading(level) = mark.kind { Kind::Heading(level.max(HEADING)) } else { mark.kind },
        });
        self.marks.extend(marks);
        self.tidy(false);
        range.start + other.text.len()
    }

    /// Follows what was typed, pasted or deleted: `text` is what the field holds now, with the cursor at `cursor`.
    pub fn follow(&mut self, text: &str, cursor: usize, pen: Option<bool>) {
        let (old, new) = (self.text.as_str(), text);
        // Of several places where a letter may have been put in ("aa" to "aaa"), it is the one at the cursor.
        let below: usize = old.chars().rev().zip(new[cursor..].chars().rev()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
        let above: usize = old[..old.len() - below].chars().zip(new[..new.len() - below].chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
        let (range, with) = (above..old.len() - below, new[above..new.len() - below].to_string());
        self.splice(range, &with, pen);
    }

    fn cut_out(&mut self, range: Range<usize>, kind: &Kind) {
        let mut rest = Vec::new();
        for mark in self.marks.drain(..) {
            if mark.kind != *kind || mark.range.end <= range.start || mark.range.start >= range.end {
                rest.push(mark);
                continue;
            }
            let (before, after) = (mark.range.start..range.start, range.end..mark.range.end);
            rest.extend([before, after].into_iter().filter(|piece| piece.start < piece.end).map(|range| Mark { range, kind: mark.kind.clone() }));
        }
        self.marks = rest;
    }

    /// Whether every word in `range` is bold; of an empty one, what is typed there.
    pub fn is_bold(&self, range: &Range<usize>) -> bool {
        let bold = |at: usize| self.marks.iter().any(|mark| mark.kind == Kind::Bold && mark.range.contains(&at));
        if range.is_empty() {
            return self.text[..range.start].chars().next_back().is_some_and(|c| !c.is_whitespace() && bold(range.start - c.len_utf8()));
        }
        let mut words = self.text[range.clone()].char_indices().filter(|(_, c)| !c.is_whitespace()).peekable();
        words.peek().is_some() && words.all(|(at, _)| bold(range.start + at))
    }

    pub fn toggle_bold(&mut self, range: Range<usize>) {
        if self.is_bold(&range) {
            self.cut_out(range, &Kind::Bold);
        } else {
            self.marks.push(Mark { range, kind: Kind::Bold });
        }
        self.tidy(false);
    }

    pub fn is_heading(&self, at: usize) -> bool {
        let line = self.line_at(at);
        self.marks.iter().any(|mark| mark.is_heading() && mark.range == line)
    }

    /// What the line at `at` begins with.
    pub fn list_sign(&self, at: usize) -> Option<&'static str> {
        self.part(self.line_at(at)).sign().0
    }

    /// Makes the selected lines headings, or plain lines again. Returns where the selection is then.
    pub fn toggle_heading(&mut self, selected: Range<usize>) -> Range<usize> {
        let on = !self.lines_in(&selected).iter().all(|line| self.is_heading(line.start));
        // A heading is no line of a list.
        let selected = if on { self.put_signs(selected, None) } else { selected };
        let lines = self.lines_in(&selected);
        self.marks.retain(|mark| !(mark.is_heading() && lines.iter().any(|line| line.start == mark.range.start)));
        if on {
            self.marks.extend(lines.into_iter().filter(|line| !line.is_empty() || selected.is_empty()).map(|range| Mark { range, kind: Kind::Heading(HEADING) }));
        }
        self.tidy(false);
        selected
    }

    /// Makes the selected lines a list, or plain lines again. Returns where the selection is then.
    pub fn toggle_list(&mut self, selected: Range<usize>, sign: &'static str) -> Range<usize> {
        // A ticked box is still one.
        let same = |found: Option<&str>| found == Some(sign) || (sign, found) == (TODO, Some(DONE));
        let lines = self.lines_in(&selected);
        let several = lines.len() > 1;
        let on = !lines.iter().all(|line| same(self.list_sign(line.start)) || several && line.is_empty());
        self.marks.retain(|mark| !(mark.is_heading() && lines.iter().any(|line| line.start == mark.range.start)));
        self.put_signs(selected, on.then_some(sign))
    }

    fn put_signs(&mut self, mut selected: Range<usize>, sign: Option<&'static str>) -> Range<usize> {
        let lines = self.lines_in(&selected);
        let several = lines.len() > 1;
        for line in lines.into_iter().rev() {
            let (old, words) = self.part(line.clone()).sign();
            if several && line.is_empty() || old == sign {
                continue;
            }
            let from = line.start + words - old.map_or(0, str::len);
            let to = line.start + words;
            let with = sign.unwrap_or_default();
            self.splice(from..to, with, Some(false));
            let moved = |at: usize| if at >= to { at - to + from + with.len() } else { at.min(from) };
            selected = moved(selected.start)..moved(selected.end);
        }
        selected
    }

    /// After Enter: the line above, whose list goes on in the line at `at`. What to put in the place of which range; an
    /// empty line of a list ends it instead.
    pub fn next_line(&self, at: usize) -> Option<(Range<usize>, String)> {
        let line = self.line_at(at);
        let above = self.line_at(line.start.checked_sub(1)?);
        let old = self.part(above.clone());
        let (sign, words) = old.sign();
        let (words, next) = match (sign, NUMBERED.captures(&old.text)) {
            (Some(sign), _) => (words, format!("{}{}", &old.text[..words - sign.len()], if sign == DONE { TODO } else { sign })),
            (None, Some(c)) => (c[0].len(), format!("{}{}{} ", &c[1], c[2].parse::<u64>().ok()? + 1, &c[3])),
            _ => return None,
        };
        if old.text[words..].trim().is_empty() {
            return line.is_empty().then(|| (above.start..line.end, String::new()));
        }
        Some((line.start..line.start, next))
    }

    /// Words typed in front of the sign of a point, as after the Home key, belong to the point: the sign goes back to the
    /// front. `at` is the cursor behind them; returns where it is then.
    pub fn sign_first(&mut self, at: usize) -> Option<usize> {
        let typed = self.text[self.line_at(at).start..at].trim_start_matches([' ', '\t']).len();
        let sign = [BULLET, TODO, DONE].into_iter().find(|sign| typed > 0 && self.text[at..].starts_with(sign))?;
        self.splice(at..at + sign.len(), "", Some(false));
        self.splice(at - typed..at - typed, sign, Some(false));
        Some(at + sign.len())
    }

    /// What is written like Markdown at the start of the line at `at` becomes what it stands for. The range that goes, and
    /// what the line is then.
    pub fn typed_sign(&self, at: usize) -> Option<(Range<usize>, Typed)> {
        static SIGN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([ \t]*)([-*+]|\[[ xX]?\]|#{1,3}) ").unwrap());
        let line = self.line_at(at);
        let c = SIGN.captures(&self.text[line.clone()])?;
        let typed = match &c[2] {
            "-" | "*" | "+" => Typed::List(BULLET),
            "[]" | "[ ]" => Typed::List(TODO),
            "[x]" | "[X]" => Typed::List(DONE),
            _ => Typed::Heading,
        };
        Some((line.start + if typed == Typed::Heading { 0 } else { c[1].len() }..line.start + c[0].len(), typed))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Typed {
    List(&'static str),
    Heading,
}

/// Whether a text from the clipboard is written in Markdown, as assistants and other programs hand it over.
pub fn looks_like_markdown(text: &str) -> bool {
    text.contains("**") || text.lines().any(|line| HEADING_LINE.is_match(line) || LIST_LINE.is_match(line) && !RULE.is_match(line))
}

/// Every line shown, with the Markdown it comes from.
fn read_lines(markdown: &str) -> Vec<(Rich, String)> {
    let mut code = false;
    let mut lines: Vec<(Rich, String)> = Vec::new();
    for line in markdown.trim_end().trim_start_matches(['\r', '\n']).lines() {
        let edge = line.trim_start().starts_with("```");
        // The empty line below a heading is only there for the file.
        if line.trim().is_empty() && !code && lines.last().is_some_and(|(above, _)| above.what() == Line::Heading) {
            continue;
        }
        let rich = if code || edge { Rich { text: line.to_string(), marks: Vec::new() } } else { read_line(line) };
        lines.push((rich, line.to_string()));
        code ^= edge;
    }
    lines
}

fn read_line(line: &str) -> Rich {
    let mut rich = Rich::default();
    if let Some(c) = HEADING_LINE.captures(line) {
        inline(&c[2], &mut rich);
        let whole = 0..rich.text.len();
        rich.marks.push(Mark { range: whole, kind: Kind::Heading(c[1].len()) });
    } else if RULE.is_match(line) || line.trim_start().starts_with('|') {
        rich.text = line.trim_end().to_string();
    } else if let Some(c) = LIST_LINE.captures(line) {
        let sign = match c.get(2).map(|sign| sign.as_str()) {
            None => BULLET,
            Some(" ") => TODO,
            Some(_) => DONE,
        };
        rich.text = format!("{}{sign}", &c[1]);
        inline(c[3].trim_end(), &mut rich);
    } else {
        // Two spaces or a backslash at the end stand for the break one sees.
        let line = line.trim_end();
        inline(line.strip_suffix('\\').filter(|rest| !rest.ends_with('\\')).unwrap_or(line), &mut rich);
    }
    rich.tidy(true);
    rich
}

/// Bold, links and the like inside a line.
fn inline(markdown: &str, rich: &mut Rich) {
    let mut rest = markdown;
    let mut before: Option<char> = None;
    while let Some(c) = rest.chars().next() {
        let next = rest[c.len_utf8()..].chars().next();
        if let ('\\', Some(plain)) = (c, next.filter(char::is_ascii_punctuation)) {
            rich.text.push(plain);
            (rest, before) = (&rest[2..], Some(plain));
        } else if let Some((inside, kind, len)) = signed(rest, before) {
            let start = rich.text.len();
            if kind == Kind::Code { rich.text.push_str(inside) } else { inline(inside, rich) }
            let range = start..rich.text.len();
            rich.marks.push(Mark { range, kind });
            before = rest[..len].chars().next_back();
            rest = &rest[len..];
        } else {
            rich.text.push(c);
            (rest, before) = (&rest[c.len_utf8()..], Some(c));
        }
    }
}

/// What stands between a pair of signs at the start of `rest`, what it means, and how long it is with its signs.
fn signed(rest: &str, before: Option<char>) -> Option<(&str, Kind, usize)> {
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[((?:\\.|[^\[\]\\])+)\]\(([^()\s]+)\)").unwrap());
    if let Some(c) = LINK.captures(rest).filter(|_| before != Some('!')) {
        return Some((c.get(1)?.as_str(), Kind::Link(c[2].to_string()), c[0].len()));
    }
    let (sign, kind) = [("**", Kind::Bold), ("__", Kind::Bold), ("~~", Kind::Struck), ("`", Kind::Code), ("*", Kind::Italic), ("_", Kind::Italic)].into_iter().find(|(sign, _)| rest.starts_with(sign))?;
    let body = &rest[sign.len()..];
    let in_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    if body.starts_with(char::is_whitespace) || sign.starts_with('_') && in_word(before) {
        return None;
    }
    let one = &sign[..1];
    let mut at = 0;
    while let Some(found) = body[at..].find(sign) {
        let mut end = at + found;
        // "***": the outer pair closes last.
        while sign.len() == 2 && body[end + 2..].starts_with(one) {
            end += 1;
        }
        let run = body[end..].len() - body[end..].trim_start_matches(one).len();
        let last = body[..end].chars().next_back();
        let single = sign.len() == 2 || kind == Kind::Code || run % 2 == 1;
        let after = body[end + sign.len()..].chars().next();
        if end > 0 && single && !last.is_some_and(|c| c.is_whitespace() || c == '\\' && kind != Kind::Code) && !(sign.starts_with('_') && in_word(after)) {
            let end = if sign.len() == 1 && kind != Kind::Code { end + run - 1 } else { end };
            return Some((&body[..end], kind, end + 2 * sign.len()));
        }
        at = end + run.max(1);
    }
    None
}

/// One line as Markdown.
fn write_line(line: &Rich) -> String {
    let (sign, words) = line.sign();
    let level = line.marks.iter().find_map(|mark| if let Kind::Heading(level) = mark.kind { Some(level) } else { None });
    let indent = &line.text[..words - sign.map_or(0, str::len)];
    let head = match (level, sign) {
        (Some(level), _) => "#".repeat(level) + " ",
        (_, Some(BULLET)) => format!("{indent}- "),
        (_, Some(TODO)) => format!("{indent}- [ ] "),
        (_, Some(_)) => format!("{indent}- [x] "),
        // Four spaces in front would make it code.
        _ if line.what() == Line::List => indent.to_string(),
        _ => String::new(),
    };
    let body = line.part(if level.is_some() { 0 } else { words }..line.text.len());
    let plain = format!("{head}{}", signs(&body, false));
    let mut wanted = Rich { text: format!("{}{}", if head.is_empty() { "" } else { &line.text[..words] }, body.text), marks: Vec::new() };
    if level.is_some() {
        wanted = line.clone();
    } else {
        let at = wanted.text.len() - body.text.len();
        wanted.marks = body.marks.iter().map(|mark| Mark { range: mark.range.start + at..mark.range.end + at, kind: mark.kind.clone() }).collect();
    }
    wanted.text.truncate(wanted.text.trim_end().len());
    let read = read_line(&plain);
    // Whoever writes "- " or "1. " by hand means a list.
    if read == wanted || read.text != line.text && line.what() == Line::List && sign.is_none() {
        return plain.trim_end().to_string();
    }
    // Signs that run into each other ("*a***b**") are read as others. The words count more than how they look.
    let mut careful = String::new();
    for dropped in [&[] as &[Kind], &[Kind::Italic, Kind::Struck], &[Kind::Italic, Kind::Struck, Kind::Bold, Kind::Code]] {
        let mut body = body.clone();
        body.marks.retain(|mark| !dropped.contains(&mark.kind));
        careful = signs(&body, true);
        if head.is_empty() && careful.starts_with('#') {
            careful.insert(0, '\\');
        }
        careful = format!("{head}{careful}").trim_end().to_string();
        let read = read_line(&careful);
        if read.text == wanted.text && read.marks.len() >= body.marks.len() {
            break;
        }
    }
    careful
}

/// The words of a line with the signs of its marks. `careful`: signs that are words get a backslash.
fn signs(line: &Rich, careful: bool) -> String {
    let marks: Vec<&Mark> = line.marks.iter().filter(|mark| !mark.is_heading()).collect();
    let cuts: BTreeSet<usize> = marks.iter().flat_map(|mark| [mark.range.start, mark.range.end]).chain([0, line.text.len()]).collect();
    let cuts: Vec<usize> = cuts.into_iter().collect();
    let pair = |mark: &Mark| match &mark.kind {
        Kind::Bold => ("**".to_string(), "**".to_string()),
        Kind::Struck => ("~~".to_string(), "~~".to_string()),
        Kind::Italic => ("*".to_string(), "*".to_string()),
        Kind::Code => ("`".to_string(), "`".to_string()),
        Kind::Link(to) => ("[".to_string(), format!("]({to})")),
        Kind::Heading(_) => Default::default(),
    };
    let mut open: Vec<&Mark> = Vec::new();
    let mut out = String::new();
    for cut in cuts.windows(2) {
        let want: Vec<&Mark> = marks.iter().copied().filter(|mark| mark.range.start <= cut[0] && mark.range.end >= cut[1]).collect();
        let keep = open.iter().zip(&want).take_while(|(a, b)| std::ptr::eq(**a, **b)).count();
        open.drain(keep..).rev().for_each(|mark| out.push_str(&pair(mark).1));
        for mark in &want[keep..] {
            out.push_str(&pair(mark).0);
            open.push(mark);
        }
        let code = want.iter().any(|mark| mark.kind == Kind::Code);
        for c in line.text[cut[0]..cut[1]].chars() {
            if careful && !code && matches!(c, '\\' | '*' | '_' | '`' | '[' | ']' | '~') {
                out.push('\\');
            }
            out.push(c);
        }
    }
    open.into_iter().rev().for_each(|mark| out.push_str(&pair(mark).1));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "### Kurzfassung\n\nDie **Praxis Lindner** braucht _sechs_ Plätze, siehe [Angebot](https://example.org/a_b_c).\n\n### Aufgaben\n\n- [ ] **Ich:** Angebot fertig machen (Mittwoch)\n- [x] Mia: Einladung\n  - mit `Link_1_2`\n- Ben\n\n1. Eins\n2. Zwei\n\n| a | **b** |\n|---|---|\n\n---\n\n2 * 3 * 4, ein_name_hier";

    fn shown(markdown: &str) -> String {
        Rich::read(markdown).text
    }

    /// The marks with their words, for comparing.
    fn marked(rich: &Rich) -> Vec<(&str, Kind)> {
        rich.marks.iter().map(|mark| (&rich.text[mark.range.clone()], mark.kind.clone())).collect()
    }

    #[test]
    fn no_sign_of_markdown_is_left() {
        let rich = Rich::read(NOTE);
        assert_eq!(rich.text, "Kurzfassung\nDie Praxis Lindner braucht sechs Plätze, siehe Angebot.\n\nAufgaben\n☐ Ich: Angebot fertig machen (Mittwoch)\n☑ Mia: Einladung\n  • mit Link_1_2\n• Ben\n\n1. Eins\n2. Zwei\n\n| a | **b** |\n|---|---|\n\n---\n\n2 * 3 * 4, ein_name_hier");
        assert_eq!(marked(&rich), [
            ("Kurzfassung", Kind::Heading(3)),
            ("Praxis Lindner", Kind::Bold),
            ("sechs", Kind::Italic),
            ("Angebot", Kind::Link("https://example.org/a_b_c".into())),
            ("Aufgaben", Kind::Heading(3)),
            ("Ich:", Kind::Bold),
            ("Link_1_2", Kind::Code),
        ]);
        assert_eq!(shown("a  \nb\\\nc"), "a\nb\nc");
        assert_eq!(marked(&Rich::read("***beides*** und **fett *schräg* fett**")), [("beides", Kind::Bold), ("beides", Kind::Italic), ("fett schräg fett", Kind::Bold), ("schräg", Kind::Italic)]);
        assert_eq!(shown("** kein Fett ** und \\*Stern\\* und 5 ** 3"), "** kein Fett ** und *Stern* und 5 ** 3");
        assert_eq!(shown("```\n# **Code**\n```"), "```\n# **Code**\n```");
    }

    #[test]
    fn what_nobody_touched_stays_to_the_letter() {
        for note in [NOTE, "* Stern\n+ Plus\n-   Weit\n__alt__ und ***x***\nzwei\nZeilen", "Text\n- Liste\nweiter\n> Zitat\n\n\n\nweit unten", "```\ncode\n\n```\nText"] {
            let mut rich = Rich::read(note);
            assert_eq!(rich.write(note), note);
            // Only the line that changed is written anew.
            let end = rich.text.len();
            rich.follow(&format!("{}!", rich.text), end + 1, None);
            // Words that ran on in the next line are two lines for whoever edits them, and stay that.
            assert_eq!(rich.write(note).replace("  \n", "\n"), format!("{note}!"));
        }
    }

    /// Types `with` at the end of the first `after`.
    fn type_after(rich: &mut Rich, after: &str, with: &str) {
        let at = rich.text.find(after).unwrap() + after.len();
        let text = format!("{}{with}{}", &rich.text[..at], &rich.text[at..]);
        rich.follow(&text, at + with.len(), None);
    }

    #[test]
    fn what_is_typed_becomes_markdown() {
        let mut rich = Rich::read(NOTE);
        type_after(&mut rich, "Praxis Lindner", "s");
        type_after(&mut rich, "Mia: Einladung", " verschicken");
        type_after(&mut rich, "Aufgaben", " heute");
        type_after(&mut rich, "• Ben", "\n• Neu");
        let new = rich.write(NOTE);
        assert_eq!(new, NOTE.replace("Lindner**", "Lindners**").replace("Einladung", "Einladung verschicken").replace("Aufgaben", "Aufgaben heute").replace("- Ben", "- Ben\n- Neu").replace("_sechs_", "*sechs*"));

        // Lines stay lines, a paragraph after a list is none of its points, a heading has room around it.
        let write = |text: &str| Rich { text: text.into(), marks: vec![] }.write("");
        assert_eq!(write("eins\nzwei"), "eins  \nzwei");
        assert_eq!(shown(&write("eins\nzwei")), "eins\nzwei");
        assert_eq!(write("• Punkt\nText"), "- Punkt\n\nText");
        let mut rich = Rich { text: "Text\nTitel\nmehr".into(), marks: vec![] };
        rich.toggle_heading(6..6);
        assert_eq!(rich.write(""), "Text\n\n### Titel\n\nmehr");

        // Signs that are meant as letters.
        for text in ["*nur so*", "# 5 Stück", "a_b und _c_", "[x](y)", "2 * 3 * 4", "5 \\ 6", "**"] {
            assert_eq!(Rich::read(&write(text)), Rich { text: text.into(), marks: vec![] }, "{}", write(text));
        }
        assert_eq!(write("2 * 3 * 4 # 5"), "2 * 3 * 4 # 5", "no backslash where none is needed");
        assert_eq!(shown(&write("- von Hand")), "• von Hand");
    }

    #[test]
    fn bold_stays_on_its_words() {
        let bold = |rich: &Rich| rich.marks.iter().filter(|m| m.kind == Kind::Bold).map(|m| rich.text[m.range.clone()].to_string()).collect::<Vec<_>>();
        let start = Rich::read("vor **fett** nach");
        let edit = |range: Range<usize>, with: &str, pen| {
            let mut rich = start.clone();
            rich.splice(range, with, pen);
            (rich.text.clone(), bold(&rich).join("|"))
        };
        let is = |text: &str, bold: &str| (text.to_string(), bold.to_string());
        assert_eq!(edit(0..0, "X", None), is("Xvor fett nach", "fett"));
        assert_eq!(edit(4..4, "X", None), is("vor Xfett nach", "fett"));
        assert_eq!(edit(6..6, "X", None), is("vor feXtt nach", "feXtt"));
        assert_eq!(edit(8..8, "er", None), is("vor fetter nach", "fetter"));
        assert_eq!(edit(8..8, " so", None), is("vor fett so nach", "fett"));
        assert_eq!(edit(8..8, "er", Some(false)), is("vor fetter nach", "fett"));
        assert_eq!(edit(6..6, "X", Some(false)), is("vor feXtt nach", "fe|tt"));
        assert_eq!(edit(1..1, " ab ", Some(true)), is("v ab or fett nach", " ab |fett"));
        assert_eq!(edit(4..8, "neu", None), is("vor neu nach", "neu"));
        assert_eq!(edit(2..6, "", None), is("vott nach", "tt"));
        assert_eq!(edit(6..10, "", None), is("vor feach", "fe"));
        assert_eq!(edit(0..13, "", None), is("", ""));
        assert_eq!(edit(6..6, "\n", None), is("vor fe\ntt nach", "fe|tt"));

        let mut rich = start.clone();
        rich.toggle_bold(5..7);
        assert_eq!(rich.write(""), "vor **f**et**t** nach");
        rich.toggle_bold(0..13);
        assert_eq!(rich.write(""), "**vor fett nach**");
        assert!(rich.is_bold(&(0..13)) && rich.is_bold(&(13..13)));
        // Selected with the space behind it.
        let mut rich = Rich::read("ein Wort hier");
        rich.toggle_bold(4..9);
        assert_eq!(rich.write(""), "ein **Wort** hier");
    }

    #[test]
    fn a_heading_is_its_line() {
        let start = Rich::read("oben\n\n### Titel\n\nunten");
        assert_eq!(start.text, "oben\n\nTitel\nunten");
        let edit = |range: Range<usize>, with: &str| {
            let mut rich = start.clone();
            rich.splice(range, with, None);
            rich.marks.iter().map(|m| rich.text[m.range.clone()].to_string()).collect::<Vec<_>>().join("|")
        };
        assert_eq!(edit(6..6, "Der "), "Der Titel");
        assert_eq!(edit(11..11, " neu"), "Titel neu");
        assert_eq!(edit(6..6, "\n"), "Titel", "pushed down");
        assert_eq!(edit(8..8, "\n"), "Ti", "cut in two");
        assert_eq!(edit(11..11, "\n"), "Titel", "the next line is a plain one");
        assert_eq!(edit(5..6, ""), "Titel", "an empty line above goes");
        assert_eq!(edit(4..6, ""), "", "joined to the line above");
        assert_eq!(edit(11..12, ""), "Titelunten");
        assert_eq!(edit(6..12, ""), "", "gone with its line");
        let mut rich = start.clone();
        rich.splice(6..11, "", None);
        rich.splice(6..6, "Neu", None);
        assert_eq!(rich.write(""), "oben\n\n### Neu\n\nunten", "deleted and typed anew");
        assert_eq!(rich.toggle_heading(6..6), 6..6);
        assert!(rich.marks.is_empty());
    }

    #[test]
    fn lists_come_and_go() {
        let mut rich = Rich { text: "eins\nzwei\n\ndrei".into(), marks: vec![] };
        let selected = rich.toggle_list(2..12, TODO);
        assert_eq!(rich.text, "☐ eins\n☐ zwei\n\n☐ drei");
        assert_eq!(&rich.text[selected.clone()], "ns\n☐ zwei\n\n☐ d");
        rich.toggle_list(selected.clone(), BULLET);
        assert_eq!(rich.text, "• eins\n• zwei\n\n• drei");
        let selected = rich.toggle_list(selected, BULLET);
        assert_eq!((rich.text.as_str(), &rich.text[selected]), ("eins\nzwei\n\ndrei", "ns\nzwei\n\nd"));
        assert_eq!(rich.toggle_list(10..10, TODO), 14..14, "an empty line can become one, too");
        assert_eq!(rich.text, "eins\nzwei\n☐ \ndrei");
        assert_eq!(rich.write(""), "eins  \nzwei\n- [ ]\n\ndrei");

        let mut rich = Rich::read("### Titel");
        rich.toggle_list(0..0, BULLET);
        assert_eq!(rich.write(""), "- Titel");
        rich.toggle_heading(3..3);
        assert_eq!(rich.write(""), "### Titel");
        let mut rich = Rich::read("- **a** b");
        rich.toggle_list(4..4, TODO);
        assert_eq!(rich.write(""), "- [ ] **a** b");
    }

    #[test]
    fn markdown_from_the_clipboard_arrives_as_what_it_means() {
        let mut rich = Rich::read("oben\n\nunten");
        let at = rich.insert(5..5, Rich::read("## Titel\n\n- **a** b\n- [ ] c"));
        assert_eq!((rich.text.as_str(), &rich.text[..at]), ("oben\nTitel\n• a b\n☐ c\nunten", "oben\nTitel\n• a b\n☐ c"));
        assert_eq!(rich.write(""), "oben\n\n### Titel\n\n- **a** b\n- [ ] c\n\nunten");
    }

    #[test]
    fn enter_goes_on_with_a_list_and_ends_it() {
        let after = |text: &str| {
            let rich = Rich { text: text.replace('|', ""), marks: vec![] };
            rich.next_line(text.find('|').unwrap()).map(|(range, with)| {
                let mut text = rich.text.clone();
                text.replace_range(range, &with);
                text
            })
        };
        assert_eq!(after("• a\n|").as_deref(), Some("• a\n• "));
        assert_eq!(after("☑ a\n|b").as_deref(), Some("☑ a\n☐ b"));
        assert_eq!(after("  • a\n|\nb").as_deref(), Some("  • a\n  • \nb"));
        assert_eq!(after("• a\n• \n|\nb").as_deref(), Some("• a\n\nb"));
        assert_eq!(after("9. a\n|").as_deref(), Some("9. a\n10. "));
        assert_eq!(after("a\n|"), None);
        assert_eq!(after("|a"), None);
    }

    #[test]
    fn signs_typed_by_habit_become_what_they_mean() {
        let typed = |text: &str| Rich { text: text.into(), marks: vec![] }.typed_sign(text.len());
        assert_eq!(typed("a\n- "), Some((2..4, Typed::List(BULLET))));
        assert_eq!(typed("  [] "), Some((2..5, Typed::List(TODO))));
        assert_eq!(typed("## "), Some((0..3, Typed::Heading)));
        assert_eq!(typed("- eins"), Some((0..2, Typed::List(BULLET))));
        assert_eq!(typed("a - "), None);
        assert_eq!(typed("-5 Grad"), None);
        let mut rich = Rich { text: "• zu **Montag** da".into(), marks: vec![] };
        let at = rich.text.find(" da").unwrap();
        assert_eq!(rich.take_stars(at).map(|at| &rich.text[..at]), Some("• zu Montag"));
        assert_eq!(rich.write(""), "- zu **Montag** da");
        assert_eq!(Rich { text: "2 ** 3 **".into(), marks: vec![] }.take_stars(9), None);
        assert!(looks_like_markdown("Hallo\n- eins\n- zwei") && looks_like_markdown("**So** geht es") && !looks_like_markdown("2 * 3\n---\nEin Satz - mit Strich."));
    }

    #[test]
    fn words_typed_in_front_of_a_point_belong_to_it() {
        let typed = |text: &str, with: &str| {
            let mut rich = Rich { text: text.into(), marks: vec![] };
            let at = rich.text.find(with).unwrap() + with.len();
            rich.sign_first(at).map(|at| (format!("{}|{}", &rich.text[..at], &rich.text[at..]), rich.write("")))
        };
        assert_eq!(typed("a\nü• alt", "ü"), Some(("a\n• ü|alt".into(), "a\n- üalt".into())));
        assert_eq!(typed("  Neu ☐ Mia", "Neu "), Some(("  ☐ Neu |Mia".into(), "  - [ ] Neu Mia".into())));
        assert_eq!(typed("a\n  • alt", "\n  "), None, "moved in, nothing typed");
        assert_eq!(typed("• alt", "• a"), None);
    }

    /// Random edits: whatever is typed and marked, the file says the same when it is read again.
    #[test]
    fn nothing_gets_lost_on_the_way_to_the_file_and_back() {
        let mut seed = std::env::var("SEED").map_or(7u64, |seed| seed.parse().unwrap());
        let mut random = move |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n.max(1)
        };
        for _ in 0..400 {
            let mut rich = Rich::read(NOTE);
            let mut file = NOTE.to_string();
            for _ in 0..12 {
                let places: Vec<usize> = rich.text.char_indices().map(|(at, _)| at).chain([rich.text.len()]).collect();
                let (a, b) = (places[random(places.len())], places[random(places.len())]);
                let far = a.min(b)..a.max(b);
                let near = far.start..places[(places.iter().position(|p| *p == far.start).unwrap() + random(6)).min(places.len() - 1)];
                match random(8) {
                    0..=3 => {
                        let with = ["", "x", "ä", "\n", " ", "• ", "*", "_", "**a**", "# ", "zwei Wörter", "`", "\\", "[", "\n\n"][random(15)];
                        let mut text = rich.text.clone();
                        text.replace_range(near.clone(), with);
                        rich.follow(&text, near.start + with.len(), [None, None, Some(true), Some(false)][random(4)]);
                        assert_eq!(rich.text, text);
                    }
                    4 => rich.toggle_bold(near),
                    5 => drop(rich.toggle_heading(near)),
                    6 => drop(rich.toggle_list(near, [BULLET, TODO][random(2)])),
                    _ => {
                        file = rich.write(&file);
                        assert_eq!(Rich::read(&file).write(&file), file);
                    }
                }
                for mark in &rich.marks {
                    assert!(rich.text.is_char_boundary(mark.range.start) && rich.text.is_char_boundary(mark.range.end), "{rich:?}");
                }
            }
            let words = |text: &str| text.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
            let read = Rich::read(&rich.write(&file));
            assert_eq!(words(&read.text), words(&rich.text), "{}", rich.write(&file));
        }
    }
}
