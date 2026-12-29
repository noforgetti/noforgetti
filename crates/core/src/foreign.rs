//! A transcript that another program wrote, brought along instead of being made again: noScribe's HTML, and the subtitles
//! (WebVTT, SRT) that nearly every program can save. It becomes a note like any other, with its speakers and times, and
//! plays when its audio is found.

use crate::audio_file;
use crate::i18n::t;
use crate::spoken;
use crate::transcribe::Line;
use crate::transcript::Speaker;
use anyhow::{Result, ensure};
use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// noScribe marks what was said with `<a name="ts_1200_4500_S01">`; its editor closes the mark at once, so the words are
/// what stands between one mark and the next.
static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<a\s[^>]*?(?:name|href)="ts_(\d+)_(\d+)_?([^"]*)"[^>]*>"#).unwrap());
static PARAGRAPH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<p[\s>]").unwrap());
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").unwrap());
static ENTITY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&(?:#(\d{1,7})|#x([0-9a-fA-F]{1,6})|(amp|lt|gt|quot|apos|nbsp));").unwrap());
static CUE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^[ \t]*(?:(\d+):)?(\d{1,2}):(\d{2})[.,](\d{3})[ \t]*-->[ \t]*(?:(\d+):)?(\d{1,2}):(\d{2})[.,](\d{3}).*\n((?:.*\S.*(?:\n|\z))*)").unwrap()
});
static VOICE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*<v[^\s>]*\s+([^>]+)>").unwrap());
static AUDIO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"name="audio_source"\s+content="([^"]+)"|(?m)^NOTE media: (.+)$"#).unwrap());
static LABEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([^:]{1,60}):\s+").unwrap());
/// What a program calls a voice nobody has named: "S01", "SPEAKER_00", "Speaker 1".
static UNNAMED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:s|speaker|sprecher)[ _]?\d+$").unwrap());
/// Times and pauses written into the text; both are known without them.
static WRITTEN_IN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\d{1,2}:\d{2}:\d{2}\]|\(\.+\)|^\(\d+ [^()]*\)$").unwrap());

pub struct Brought {
    pub lines: Vec<Line>,
    /// The audio it was made from, if it is still where the file says or lies beside it.
    pub audio: Option<PathBuf>,
    /// The program that wrote it, if the file says so.
    pub by: &'static str,
}

/// A stretch between two marks, or a subtitle.
struct Piece {
    start: f32,
    end: f32,
    voice: String,
    text: String,
    /// It begins a paragraph.
    opens: bool,
}

/// The transcript in `file`; `None` when its name says that it is something else.
pub fn read(file: &Path) -> Result<Option<Brought>> {
    let kind = file.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let html = matches!(kind.as_str(), "html" | "htm");
    if !html && !matches!(kind.as_str(), "vtt" | "srt") {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&std::fs::read(file)?).replace("\r\n", "\n");
    let lines = lines(&if html { marks(&text) } else { cues(&text) }, html);
    ensure!(!lines.is_empty(), t("There is no transcript with times in this file.", "In dieser Datei steht kein Transkript mit Zeiten."));
    Ok(Some(Brought { lines, audio: audio(file, &text), by: if text.contains("noScribe") { "noScribe" } else { "" } }))
}

fn marks(html: &str) -> Vec<Piece> {
    let html = &html[..html.find("</body").unwrap_or(html.len())];
    let marks: Vec<_> = MARK.captures_iter(html).collect();
    let mut before = 0;
    let mut pieces = Vec::new();
    for (i, mark) in marks.iter().enumerate() {
        let whole = mark.get(0).unwrap();
        let ms = |i: usize| mark[i].parse::<f32>().unwrap_or(0.0) / 1000.0;
        let until = marks.get(i + 1).map_or(html.len(), |next| next.get(0).unwrap().start());
        pieces.push(Piece { start: ms(1), end: ms(2), voice: bare(&mark[3]), text: bare(&html[whole.end()..until]), opens: PARAGRAPH.is_match(&html[before..whole.start()]) });
        before = whole.end();
    }
    pieces
}

fn cues(text: &str) -> Vec<Piece> {
    let secs = |c: &regex::Captures, i: usize| {
        let n = |i: usize| c.get(i).and_then(|m| m.as_str().parse::<f32>().ok()).unwrap_or(0.0);
        n(i) * 3600.0 + n(i + 1) * 60.0 + n(i + 2) + n(i + 3) / 1000.0
    };
    CUE.captures_iter(text)
        .map(|c| Piece { start: secs(&c, 1), end: secs(&c, 5), voice: VOICE.captures(&c[9]).map(|v| bare(&v[1])).unwrap_or_default(), text: bare(&c[9]), opens: true })
        .collect()
}

/// Markup and line breaks gone, "&amp;" a "&" again.
fn bare(markup: &str) -> String {
    let text = TAG.replace_all(markup, |tag: &regex::Captures| if tag[0].starts_with("<br") || tag[0].starts_with("</p") { " " } else { "" });
    let text = ENTITY.replace_all(&text, |c: &regex::Captures| {
        let code = c.get(1).and_then(|n| n.as_str().parse().ok()).or_else(|| c.get(2).and_then(|n| u32::from_str_radix(n.as_str(), 16).ok()));
        match c.get(3).map(|name| name.as_str()) {
            Some("amp") => "&".into(),
            Some("lt") => "<".into(),
            Some("gt") => ">".into(),
            Some("quot") => "\"".into(),
            Some("apos") => "'".into(),
            _ => code.and_then(char::from_u32).map_or(" ".to_string(), String::from),
        }
    });
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Who said what. The voice stands in the mark, but its name only in the text, where the user changed it: "Mia: Hello".
/// Somebody who spoke at the same time stands between "//".
fn lines(pieces: &[Piece], html: bool) -> Vec<Line> {
    let said = |piece: &Piece| piece.text.trim_matches(['/', ' ']).to_string();
    // "So: let us start" is said once; a name opens paragraph after paragraph.
    let mut often: HashMap<String, usize> = HashMap::new();
    for label in pieces.iter().filter(|p| p.opens).filter_map(|p| LABEL.captures(&said(p)).map(|c| c[1].to_string())) {
        *often.entry(label).or_default() += 1;
    }
    // Where nearly every paragraph opens with a name, somebody who speaks once has one too.
    let opens = pieces.iter().filter(|p| p.opens).count();
    let by_name = often.values().sum::<usize>() * 5 >= opens * 4 && often.values().filter(|n| **n > 1).count() > 1;
    let a_name = |label: &str| label.split_whitespace().count() <= 3 && label.split_whitespace().all(|w| w.chars().next().is_some_and(char::is_uppercase));
    let mut names: HashMap<String, String> = HashMap::new();
    let mut unnamed: Vec<String> = Vec::new();
    let mut paragraph = String::new();
    let mut lines = Vec::new();
    for piece in pieces {
        let voice = piece.voice.trim_matches(['/', ' ']).to_string();
        let mut text = said(piece);
        let label = LABEL.captures(&text).map(|c| (c[1].to_string(), c[0].len()));
        let label = label.filter(|(label, _)| UNNAMED.is_match(label) || often.get(label).is_some_and(|n| *n > 1) || by_name && piece.opens && a_name(label) || html && piece.opens && !voice.is_empty());
        let who = if let Some((label, len)) = label {
            text.drain(..len);
            names.insert(voice, label.clone());
            label
        } else if voice.is_empty() {
            paragraph.clone()
        } else {
            names.get(&voice).unwrap_or(&voice).clone()
        };
        if piece.opens {
            paragraph.clone_from(&who);
        }
        let text = WRITTEN_IN.replace_all(&text, "").split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            continue;
        }
        let speaker = if UNNAMED.is_match(&who) {
            let n = unnamed.iter().position(|known| *known == who).unwrap_or_else(|| {
                unnamed.push(who);
                unnamed.len() - 1
            });
            Speaker::Participant(n as u32 + 1).label()
        } else {
            // A colon or an asterisk in a name would break the note's lines.
            let name: String = who.chars().filter(|c| !matches!(c, ':' | '*' | '[' | ']') && !c.is_control()).collect();
            if name.trim().is_empty() { Speaker::Others.label() } else { name.trim().to_string() }
        };
        let words = spoken::spread(&text, piece.start.into(), piece.end.max(piece.start).into()).into_iter().map(|at| at as f32).collect();
        lines.push(Line { start: piece.start, end: piece.end.max(piece.start), speaker, text, words });
    }
    lines
}

/// Nothing is fetched from a server that a file names: Windows would sign in there.
fn on_a_server(path: &str) -> bool {
    path.chars().take(2).filter(|c| matches!(c, '/' | '\\')).count() == 2
}

/// The audio the file names, or one of the same name beside it.
fn audio(file: &Path, text: &str) -> Option<PathBuf> {
    let named = AUDIO.captures(text).and_then(|c| c.get(1).or(c.get(2))).map(|m| bare(m.as_str())).unwrap_or_default();
    let name = named.rsplit(['/', '\\']).next().unwrap_or_default();
    let there = (!name.is_empty() && !on_a_server(&named)).then(|| file.parent().unwrap_or(Path::new("")).join(&named));
    let beside = (!name.is_empty()).then(|| file.with_file_name(name));
    let twins = audio_file::EXTENSIONS.iter().map(|ext| file.with_extension(ext));
    there.into_iter().chain(beside).chain(twins).find(|p| audio_file::is_supported(p) && p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(lines: &[Line]) -> Vec<(f32, &str, &str)> {
        lines.iter().map(|l| (l.start, l.speaker.as_str(), l.text.as_str())).collect()
    }

    #[test]
    fn a_noscribe_transcript_keeps_names_times_and_interjections() {
        let _german = crate::i18n::test_language(true);
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Gespräch & Co.mp3"), b"x").unwrap();
        // S01 was renamed in its editor; the voice in the mark stays as it was.
        let html = r##"<html><head><meta name="audio_source" content="D:\weg\Gespräch &amp; Co.mp3" /></head><body><div>
<p style="font-weight: 600">Gespräch</p><p><span>Transkribiert mit noScribe Vers. 0.8<br />Audiodatei: x</span></p>
<p><a name="ts_0_1000_">(12 Sekunden Pause) </a></p>
<p><a name="ts_12140_14000_S01">Mia: <span style="color: #78909C">[00:00:12]</span> Guten Tag &amp; hallo.</a><a name="ts_14000_15000_S01"> (..)</a><a name="ts_15000_16000_S01"> Also: los (lacht).</a><a name="ts_16000_16500_//S02"> //S02: Ja gern.</a><a name="ts_16500_18000_S01">// Wie geht es?</a></p>
<p><a name="ts_18000_20000_S02"></a><span>S02: Danke, </span><b>gut</b>.</p></div></body></html>"##;
        let file = dir.path().join("fertig.html");
        std::fs::write(&file, html).unwrap();
        let brought = read(&file).unwrap().unwrap();
        assert_eq!(
            said(&brought.lines),
            [
                (12.14, "Mia", "Guten Tag & hallo."),
                (15.0, "Mia", "Also: los (lacht)."),
                (16.0, "Teilnehmer 1", "Ja gern."),
                (16.5, "Mia", "Wie geht es?"),
                (18.0, "Teilnehmer 1", "Danke, gut."),
            ]
        );
        assert_eq!(brought.lines[0].words.len(), 4);
        assert_eq!((brought.audio, brought.by), (Some(dir.path().join("Gespräch & Co.mp3")), "noScribe"));

        assert!([r"\\pc\x\a.mp3", "//pc/x/a.mp3", r"/\pc\x\a.mp3"].into_iter().all(on_a_server));
        assert!(![r"D:\x\a.mp3", "/home/a.mp3", "a.mp3"].into_iter().any(on_a_server));

        // The oldest files name the voice only in the text, and any other page has no transcript.
        let old = r#"<p><a href="ts_1000_2000">S00: Guten Tag.</a><a href="ts_2000_2500"> //S01: Hallo.//</a><a href="ts_2500_4000"> Schön.</a></p>"#;
        assert_eq!(said(&lines(&marks(old), true)), [(1.0, "Teilnehmer 1", "Guten Tag."), (2.0, "Teilnehmer 2", "Hallo."), (2.5, "Teilnehmer 1", "Schön.")]);
        std::fs::write(&file, "<p>Rezept: Kuchen</p>").unwrap();
        assert!(read(&file).is_err());
        assert!(read(Path::new("ton.mp3")).unwrap().is_none());
    }

    #[test]
    fn subtitles_become_a_transcript() {
        let _german = crate::i18n::test_language(true);
        let vtt = "WEBVTT\n\nNOTE media: x.mp3\n\n1\n00:01.500 --> 00:03.000\n<v Mia Schulz>So: wir\nbeginnen.</v>\n\n01:00:04.000 --> 01:00:05.000 align:left\n<v Tom>Gut &lt;3";
        assert_eq!(said(&lines(&cues(vtt), false)), [(1.5, "Mia Schulz", "So: wir beginnen."), (3604.0, "Tom", "Gut <3")]);
        // Many write the name only when the speaker changes.
        let srt = "1\n00:00:01,000 --> 00:00:02,000\nMia: Eins.\n\n2\n00:00:02,000 --> 00:00:03,000\nMia: Zwei.\n\n3\n00:00:03,000 --> 00:00:04,000\nAlso: wir gehen.\n";
        assert_eq!(said(&lines(&cues(srt), false)), [(1.0, "Mia", "Eins."), (2.0, "Mia", "Zwei."), (3.0, "Mia", "Also: wir gehen.")]);
        // Where every line has a name, so has the one of somebody who speaks once.
        let cue = |i: usize, text: &str| format!("{i}\n00:00:0{i},000 --> 00:00:0{i},900\n{text}\n\n");
        let round: String = ["Mia: Eins.", "Tom: Zwei.", "Mia: Drei.", "Ben Vogt: Ja.", "Tom: Gut.", "also: los."].iter().enumerate().map(|(i, text)| cue(i + 1, text)).collect();
        let who: Vec<String> = lines(&cues(&round), false).into_iter().map(|l| l.speaker).collect();
        assert_eq!(who, ["Mia", "Tom", "Mia", "Ben Vogt", "Tom", "Tom"]);
    }
}
