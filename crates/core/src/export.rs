//! A note as a Word document, a PDF or subtitles (SRT, WebVTT). Each takes the note without its
//! frontmatter (`note::body`). Only what notes use is understood (headings, lists, checkboxes, quotes,
//! bold speaker labels); anything else stays plain text, so nothing gets lost.

use crate::i18n::t;
use crate::note;
use anyhow::{Context, Result, anyhow, bail};
use pdf_writer::types::{CidFontType, FontFlags, SystemInfo, UnicodeCmap};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str, TextStr};
use regex::Regex;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::LazyLock;
use subsetter::GlyphRemapper;

// ---- The note's structure -------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Title,
    /// "##" is 1, "###" 2, "####" 3.
    Heading(u8),
    Quote,
    Item { indent: usize, checked: Option<bool> },
    Paragraph,
}

struct Block {
    kind: Kind,
    text: String,
}

fn blocks(body: &str) -> Vec<Block> {
    static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,4})\s+(.*)$").unwrap());
    static ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\s*)[-*]\s+(\[[ xX]\]\s+)?(.*)$").unwrap());
    static CALLOUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[![a-z]+\]\s*").unwrap());

    let mut blocks = Vec::new();
    let mut pending: Vec<&str> = Vec::new();
    let flush = |blocks: &mut Vec<Block>, pending: &mut Vec<&str>| {
        if !pending.is_empty() {
            blocks.push(Block { kind: Kind::Paragraph, text: pending.join(" ") });
            pending.clear();
        }
    };
    for line in body.lines().map(str::trim_end) {
        // "---" separates the parts of a call; a break is all it needs.
        if line.is_empty() || line == "---" {
            flush(&mut blocks, &mut pending);
        } else if let Some(c) = HEADING.captures(line) {
            flush(&mut blocks, &mut pending);
            let kind = match c[1].len() {
                1 => Kind::Title,
                n => Kind::Heading(n as u8 - 1),
            };
            blocks.push(Block { kind, text: c[2].to_string() });
        } else if line.starts_with('>') {
            flush(&mut blocks, &mut pending);
            blocks.push(Block { kind: Kind::Quote, text: CALLOUT.replace(line.trim_start_matches(['>', ' ']), "").into_owned() });
        } else if let Some(c) = ITEM.captures(line) {
            flush(&mut blocks, &mut pending);
            let checked = c.get(2).map(|m| m.as_str().trim() != "[ ]");
            blocks.push(Block { kind: Kind::Item { indent: c[1].len() / 2, checked }, text: c[3].to_string() });
        } else {
            // A transcript line starts a paragraph of its own; plain lines that follow belong to it.
            if line.starts_with("**") {
                flush(&mut blocks, &mut pending);
            }
            pending.push(line);
        }
    }
    flush(&mut blocks, &mut pending);
    blocks
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    Plain,
    Bold,
    Italic,
    Code,
}

static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]+)\]\([^)]+\)").unwrap());

/// Bold, italic and code as runs; a link keeps its text.
fn runs(text: &str) -> Vec<(Style, String)> {
    let text = LINK.replace_all(text, "$1");
    let mut runs: Vec<(Style, String)> = Vec::new();
    let mut push = |style: Style, s: &str| match runs.last_mut() {
        Some((last, run)) if *last == style => run.push_str(s),
        _ => runs.push((style, s.to_string())),
    };
    let (mut rest, mut before) = (&text[..], None::<char>);
    while let Some(c) = rest.chars().next() {
        let marked = if let Some(r) = rest.strip_prefix("**") {
            r.find("**").filter(|&end| end > 0).map(|end| (Style::Bold, &r[..end], &r[end + 2..]))
        } else if c == '`' {
            rest[1..].find('`').filter(|&end| end > 0).map(|end| (Style::Code, &rest[1..=end], &rest[end + 2..]))
        } else if c == '_' && !before.is_some_and(char::is_alphanumeric) {
            // Up to the first "_" that no letter or digit follows: snake_case words stay plain.
            let r = &rest[1..];
            r.match_indices('_')
                .map(|(end, _)| end)
                .find(|&end| end > 0 && !r[end + 1..].chars().next().is_some_and(char::is_alphanumeric))
                .map(|end| (Style::Italic, &r[..end], &r[end + 1..]))
        } else {
            None
        };
        match marked {
            Some((style, inner, after)) => {
                push(style, inner);
                before = inner.chars().next_back();
                rest = after;
            }
            None => {
                push(Style::Plain, &rest[..c.len_utf8()]);
                before = Some(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    runs
}

fn bullet(checked: Option<bool>) -> &'static str {
    match checked {
        Some(false) => "☐ ",
        Some(true) => "☑ ",
        None => "• ",
    }
}

// ---- Word -------------------------------------------------------------------------------------------

/// A .docx with the note's headings, lists, checkboxes and bold speaker labels.
pub fn docx(body: &str) -> Result<Vec<u8>> {
    let mut paragraphs = String::new();
    for block in blocks(body) {
        let (style, text, indent) = match block.kind {
            Kind::Title => (Some("Title"), block.text, 0),
            Kind::Heading(n) => (Some(["Heading1", "Heading2", "Heading3"][usize::from(n.clamp(1, 3)) - 1]), block.text, 0),
            Kind::Quote => (Some("Quote"), block.text, 0),
            Kind::Item { indent, checked } => (Some("ListParagraph"), format!("{}{}", bullet(checked), block.text), indent),
            Kind::Paragraph => (None, block.text, 0),
        };
        paragraphs.push_str("<w:p>");
        if style.is_some() || indent > 0 {
            paragraphs.push_str("<w:pPr>");
            if let Some(style) = style {
                let _ = write!(paragraphs, "<w:pStyle w:val=\"{style}\"/>");
            }
            if indent > 0 {
                let _ = write!(paragraphs, "<w:ind w:left=\"{}\"/>", 360 * (indent + 1));
            }
            paragraphs.push_str("</w:pPr>");
        }
        for (style, run) in runs(&text) {
            let format = match style {
                Style::Plain => "",
                Style::Bold => "<w:b/>",
                Style::Italic => "<w:i/>",
                Style::Code => "<w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\"/>",
            };
            paragraphs.push_str("<w:r>");
            if !format.is_empty() {
                let _ = write!(paragraphs, "<w:rPr>{format}</w:rPr>");
            }
            let _ = write!(paragraphs, "<w:t xml:space=\"preserve\">{}</w:t></w:r>", xml(&run));
        }
        paragraphs.push_str("</w:p>");
    }

    const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    // Word's spelling check follows the note's language.
    let styles = STYLES.replace("{lang}", if note::is_german(body) { "de-DE" } else { "en-US" });
    let document = format!(
        r#"{HEAD}<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{paragraphs}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1417" w:right="1417" w:bottom="1134" w:left="1417" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    );
    let parts = [
        ("[Content_Types].xml", format!(r#"{HEAD}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#)),
        ("_rels/.rels", format!(r#"{HEAD}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/_rels/document.xml.rels", format!(r#"{HEAD}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#)),
        ("word/styles.xml", format!("{HEAD}{styles}")),
        ("word/document.xml", document),
    ];

    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in parts {
        zip.start_file(name, options)?;
        zip.write_all(content.as_bytes())?;
    }
    Ok(zip.finish()?.into_inner())
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

const STYLES: &str = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Calibri" w:cs="Calibri"/><w:sz w:val="22"/><w:lang w:val="{lang}"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:spacing w:after="240"/></w:pPr><w:rPr><w:sz w:val="48"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="360" w:after="120"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:sz w:val="32"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="80"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:b/><w:sz w:val="26"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="200" w:after="60"/><w:outlineLvl w:val="2"/></w:pPr><w:rPr><w:b/><w:sz w:val="22"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:basedOn w:val="Normal"/><w:rPr><w:i/><w:color w:val="666666"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="60"/><w:ind w:left="360"/></w:pPr></w:style></w:styles>"#;

// ---- Subtitles --------------------------------------------------------------------------------------

/// SRT or WebVTT cues from the transcript lines. Times in a note count from the start of each recorded
/// part, so a part is shifted by the lengths of the ones before it (`part_lengths`, seconds, from the
/// history). A line lasts until the next one starts, at most as long as reading it takes, and long lines
/// become several short cues. Fails when the note has no transcript lines.
pub fn subtitles(body: &str, part_lengths: &[f64], vtt: bool) -> Result<String> {
    static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\*\*\[(\d{1,2}):(\d{2}):(\d{2})\] (.+?):\*\*\s*(.*)$").unwrap());
    let mut lines: Vec<(f64, String, String)> = Vec::new();
    let (mut part, mut offset) = (None::<usize>, 0.0);
    for raw in body.lines() {
        if raw.starts_with("> [!info]") {
            if let Some(p) = part {
                offset += part_lengths.get(p).copied().unwrap_or(0.0);
            }
            part = Some(part.map_or(0, |p| p + 1));
            continue;
        }
        let Some(c) = LINE.captures(raw) else { continue };
        let number = |i: usize| c[i].parse::<f64>().unwrap_or(0.0);
        lines.push((offset + number(1) * 3600.0 + number(2) * 60.0 + number(3), c[4].to_string(), plain(&c[5])));
    }

    let mut cues = if vtt { String::from("WEBVTT\n\n") } else { String::new() };
    let mut number = 0;
    for (i, (start, speaker, text)) in lines.iter().enumerate() {
        let words: Vec<&str> = text.split_whitespace().collect();
        if words.is_empty() {
            continue;
        }
        // About 2.5 words a second, at least 1.5 s, never into the next line.
        let reading = (words.len() as f64 / 2.5).max(1.5);
        let end = match lines.get(i + 1) {
            Some((next, ..)) if next > start => (start + reading).min(*next),
            _ => start + reading,
        };
        const PER_CUE: usize = 14;
        let parts = words.len().div_ceil(PER_CUE);
        for p in 0..parts {
            let from = start + (end - start) * p as f64 / parts as f64;
            let to = start + (end - start) * (p + 1) as f64 / parts as f64;
            let chunk = words[p * PER_CUE..((p + 1) * PER_CUE).min(words.len())].join(" ");
            number += 1;
            if vtt {
                let _ = write!(cues, "{} --> {}\n<v {speaker}>{chunk}\n\n", stamp(from, '.'), stamp(to, '.'));
            } else {
                let _ = write!(cues, "{number}\n{} --> {}\n{speaker}: {chunk}\n\n", stamp(from, ','), stamp(to, ','));
            }
        }
    }
    if number == 0 {
        bail!(t("This note has no transcript to make subtitles from.", "Diese Notiz hat kein Transkript, aus dem sich Untertitel machen ließen."));
    }
    Ok(cues)
}

fn stamp(seconds: f64, separator: char) -> String {
    let ms = (seconds.max(0.0) * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}{separator}{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

fn plain(text: &str) -> String {
    LINK.replace_all(text, "$1").replace("**", "").replace("__", "").replace('`', "").trim().to_string()
}

// ---- PDF --------------------------------------------------------------------------------------------

/// A PDF of the note on A4. The text is set in the system's sans-serif font (Arial on Windows and macOS),
/// of which only the letters used are embedded: umlauts, Polish or Turkish names and other scripts come
/// out right and the file stays small.
pub fn pdf(body: &str) -> Result<Vec<u8>> {
    let files = font_files().ok_or_else(|| anyhow!(t("No font was found to write the PDF.", "Für das PDF wurde keine Schrift gefunden.")))?;
    let data = [std::fs::read(&files[0])?, std::fs::read(&files[1])?];
    let parse = |d| ttf_parser::Face::parse(d, 0).context("unreadable font");
    let mut layout = Layout::new([parse(&data[0])?, parse(&data[1])?]);
    let blocks = blocks(body);
    for block in &blocks {
        layout.block(block);
    }
    let title = blocks.iter().find(|b| b.kind == Kind::Title).map_or("", |b| b.text.as_str());
    layout.finish(&data, &plain(title))
}

fn font_files() -> Option<[PathBuf; 2]> {
    let windows = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
    [
        [windows.join("arial.ttf"), windows.join("arialbd.ttf")],
        ["/System/Library/Fonts/Supplemental/Arial.ttf".into(), "/System/Library/Fonts/Supplemental/Arial Bold.ttf".into()],
        ["/Library/Fonts/Arial.ttf".into(), "/Library/Fonts/Arial Bold.ttf".into()],
        ["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".into(), "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf".into()],
        ["/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf".into(), "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf".into()],
    ]
    .into_iter()
    .find(|pair| pair.iter().all(|p| p.is_file()))
}

const PAGE: (f32, f32) = (595.28, 841.89);
const MARGIN: f32 = 56.7; // 2 cm

/// A word or space in one font, already encoded as glyph ids of the subset.
struct Piece {
    font: usize,
    gray: bool,
    glyphs: Vec<u8>,
    width: f32,
    space: bool,
}

struct Layout<'a> {
    faces: [ttf_parser::Face<'a>; 2],
    glyphs: [GlyphRemapper; 2],
    /// Per new glyph id: its width (1/1000 em) and the character it shows, for copying text out of the PDF.
    metrics: [Vec<(f32, Option<char>)>; 2],
    pages: Vec<Vec<u8>>,
    content: Content,
    y: f32,
}

impl<'a> Layout<'a> {
    fn new(faces: [ttf_parser::Face<'a>; 2]) -> Self {
        let notdef = |face: &ttf_parser::Face| vec![(advance(face, 0), None)];
        let metrics = [notdef(&faces[0]), notdef(&faces[1])];
        Self { faces, glyphs: [GlyphRemapper::new(), GlyphRemapper::new()], metrics, pages: Vec::new(), content: Content::new(), y: PAGE.1 - MARGIN }
    }

    fn block(&mut self, block: &Block) {
        let (size, bold, before, after, indent) = match block.kind {
            Kind::Title => (20.0, true, 0.0, 10.0, 0.0),
            Kind::Heading(1) => (15.0, true, 14.0, 5.0, 0.0),
            Kind::Heading(2) => (12.5, true, 10.0, 4.0, 0.0),
            Kind::Heading(_) => (11.0, true, 8.0, 3.0, 0.0),
            Kind::Item { indent, .. } => (10.5, false, 0.0, 3.0, 14.0 * (indent + 1) as f32),
            Kind::Quote => (10.5, false, 0.0, 6.0, 10.0),
            Kind::Paragraph => (10.5, false, 0.0, 6.0, 0.0),
        };
        let leading = size * 1.4;
        if self.y < PAGE.1 - MARGIN {
            self.y -= before;
        }
        // A heading never stands alone at the bottom of a page.
        if matches!(block.kind, Kind::Title | Kind::Heading(_)) && self.y - leading * 3.0 < MARGIN {
            self.new_page();
        }

        let (mut text, mut mark) = (block.text.clone(), None);
        if let Kind::Item { checked, .. } = block.kind {
            match checked {
                Some(done) => mark = Some(done),
                None => text = format!("• {text}"),
            }
        }
        let mut pieces = Vec::new();
        for (style, run) in runs(&text) {
            let font = usize::from(bold || style == Style::Bold);
            let gray = block.kind == Kind::Quote || style == Style::Italic;
            for (i, word) in run.split(' ').enumerate() {
                if i > 0 {
                    pieces.push(self.piece(font, " ", size, true, gray));
                }
                if !word.is_empty() {
                    pieces.push(self.piece(font, word, size, false, gray));
                }
            }
        }

        let x = MARGIN + indent + if mark.is_some() { size * 1.3 } else { 0.0 };
        for (i, line) in wrap(pieces, PAGE.0 - MARGIN - x).into_iter().enumerate() {
            if self.y - leading < MARGIN {
                self.new_page();
            }
            self.y -= leading;
            if i == 0 {
                if let Some(done) = mark {
                    self.checkbox(MARGIN + indent, self.y, size, done);
                }
            }
            self.line(&line, x, self.y, size);
        }
        self.y -= after;
    }

    fn piece(&mut self, font: usize, text: &str, size: f32, space: bool, gray: bool) -> Piece {
        let mut glyphs = Vec::with_capacity(text.len() * 2);
        let mut width = 0.0;
        for c in text.chars() {
            let old = self.faces[font].glyph_index(c).map_or(0, |g| g.0);
            let new = self.glyphs[font].remap(old);
            if usize::from(new) == self.metrics[font].len() {
                self.metrics[font].push((advance(&self.faces[font], old), Some(c)));
            }
            width += self.metrics[font][usize::from(new)].0 * size / 1000.0;
            glyphs.extend(new.to_be_bytes());
        }
        Piece { font, gray, glyphs, width, space }
    }

    fn line(&mut self, pieces: &[Piece], x: f32, y: f32, size: f32) {
        self.content.begin_text();
        self.content.set_text_matrix([1.0, 0.0, 0.0, 1.0, x, y]);
        let mut state = None;
        for piece in pieces {
            if state != Some((piece.font, piece.gray)) {
                self.content.set_font(Name(if piece.font == 1 { b"F1" } else { b"F0" }), size);
                self.content.set_fill_gray(if piece.gray { 0.4 } else { 0.0 });
                state = Some((piece.font, piece.gray));
            }
            self.content.show(Str(&piece.glyphs));
        }
        self.content.end_text();
    }

    fn checkbox(&mut self, x: f32, y: f32, size: f32, done: bool) {
        let side = size * 0.75;
        self.content.set_line_width(0.7);
        self.content.set_stroke_gray(0.2);
        self.content.rect(x, y - size * 0.08, side, side);
        self.content.stroke();
        if done {
            self.content.move_to(x + side * 0.2, y + side * 0.45);
            self.content.line_to(x + side * 0.42, y + side * 0.15);
            self.content.line_to(x + side * 0.85, y + side * 0.8);
            self.content.stroke();
        }
    }

    fn new_page(&mut self) {
        let content = std::mem::replace(&mut self.content, Content::new());
        self.pages.push(content.finish().into_vec());
        self.y = PAGE.1 - MARGIN;
    }

    fn finish(mut self, data: &[Vec<u8>; 2], title: &str) -> Result<Vec<u8>> {
        self.new_page();
        let mut next = 0;
        let mut id = || {
            next += 1;
            Ref::new(next)
        };
        let (catalog, tree, info) = (id(), id(), id());
        let fonts: Vec<[Ref; 5]> = (0..2).map(|_| [id(), id(), id(), id(), id()]).collect();
        let pages: Vec<(Ref, Ref)> = self.pages.iter().map(|_| (id(), id())).collect();

        let mut pdf = Pdf::new();
        pdf.catalog(catalog).pages(tree);
        pdf.pages(tree).kids(pages.iter().map(|p| p.0)).count(pages.len() as i32);
        pdf.document_info(info).title(TextStr(title)).producer(TextStr("Noforgetti"));
        for ((page, content), stream) in pages.iter().zip(&self.pages) {
            let mut writer = pdf.page(*page);
            writer.parent(tree).media_box(Rect::new(0.0, 0.0, PAGE.0, PAGE.1)).contents(*content);
            writer.resources().fonts().pair(Name(b"F0"), fonts[0][0]).pair(Name(b"F1"), fonts[1][0]);
            writer.finish();
            pdf.stream(*content, &deflate(stream)).filter(Filter::FlateDecode);
        }

        let system = SystemInfo { registry: Str(b"Adobe"), ordering: Str(b"Identity"), supplement: 0 };
        for (i, [type0, cid, descriptor, file, cmap]) in fonts.into_iter().enumerate() {
            let face = &self.faces[i];
            let scale = 1000.0 / f32::from(face.units_per_em());
            // A subset's name starts with a six-letter tag, so viewers do not take it for the whole font.
            let name = format!("NFRGT{}+{}", ["A", "B"][i], postscript_name(face));
            let name = Name(name.as_bytes());

            pdf.type0_font(type0).base_font(name).encoding_predefined(Name(b"Identity-H")).descendant_font(cid).to_unicode(cmap);
            let mut font = pdf.cid_font(cid);
            font.subtype(CidFontType::Type2).base_font(name).system_info(system).font_descriptor(descriptor).default_width(0.0);
            font.cid_to_gid_map_predefined(Name(b"Identity"));
            font.widths().consecutive(0, self.metrics[i].iter().map(|m| m.0));
            font.finish();

            let b = face.global_bounding_box();
            pdf.font_descriptor(descriptor)
                .name(name)
                .flags(FontFlags::NON_SYMBOLIC)
                .bbox(Rect::new(f32::from(b.x_min) * scale, f32::from(b.y_min) * scale, f32::from(b.x_max) * scale, f32::from(b.y_max) * scale))
                .italic_angle(0.0)
                .ascent(f32::from(face.ascender()) * scale)
                .descent(f32::from(face.descender()) * scale)
                .cap_height(f32::from(face.capital_height().unwrap_or(face.ascender())) * scale)
                .stem_v(if i == 1 { 120.0 } else { 80.0 })
                .font_file2(file);

            let subset = subsetter::subset(&data[i], 0, &self.glyphs[i]).map_err(|e| anyhow!("font subset: {e}"))?;
            pdf.stream(file, &deflate(&subset)).filter(Filter::FlateDecode).pair(Name(b"Length1"), subset.len() as i32);

            let mut unicode = UnicodeCmap::new(Name(b"Custom"), system);
            for (gid, (_, c)) in self.metrics[i].iter().enumerate() {
                if let Some(c) = c {
                    unicode.pair(gid as u16, *c);
                }
            }
            pdf.stream(cmap, &unicode.finish());
        }
        Ok(pdf.finish())
    }
}

/// Breaks the pieces into lines no wider than `width`; a word longer than a line is split.
fn wrap(pieces: Vec<Piece>, width: f32) -> Vec<Vec<Piece>> {
    let mut lines: Vec<Vec<Piece>> = vec![Vec::new()];
    let (mut x, mut space): (f32, Option<Piece>) = (0.0, None);
    for piece in pieces {
        if piece.space {
            space = Some(piece);
            continue;
        }
        let line = lines.last_mut().unwrap();
        let gap = space.as_ref().map_or(0.0, |s| s.width);
        if !line.is_empty() && x + gap + piece.width > width {
            lines.push(Vec::new());
            x = 0.0;
        } else if let Some(s) = space.take().filter(|_| !line.is_empty()) {
            x += s.width;
            line.push(s);
        }
        space = None;
        for part in split_long(piece, width) {
            if x + part.width > width && !lines.last().unwrap().is_empty() {
                lines.push(Vec::new());
                x = 0.0;
            }
            x += part.width;
            lines.last_mut().unwrap().push(part);
        }
    }
    lines.retain(|l| !l.is_empty());
    lines
}

/// A word wider than the line (a long link) in pieces that fit.
fn split_long(piece: Piece, width: f32) -> Vec<Piece> {
    if piece.width <= width || piece.glyphs.len() <= 2 {
        return vec![piece];
    }
    let per_glyph = piece.width / (piece.glyphs.len() / 2) as f32;
    let fit = ((width / per_glyph) as usize).max(1) * 2;
    piece
        .glyphs
        .chunks(fit)
        .map(|chunk| Piece { font: piece.font, gray: piece.gray, glyphs: chunk.to_vec(), width: per_glyph * (chunk.len() / 2) as f32, space: false })
        .collect()
}

fn advance(face: &ttf_parser::Face, glyph: u16) -> f32 {
    f32::from(face.glyph_hor_advance(ttf_parser::GlyphId(glyph)).unwrap_or(0)) * 1000.0 / f32::from(face.units_per_em())
}

fn postscript_name(face: &ttf_parser::Face) -> String {
    let name = face.names().into_iter().filter(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME).find_map(|n| n.to_string()).unwrap_or_default();
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    if name.is_empty() { "Sans".into() } else { name }
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = encoder.write_all(data);
    encoder.finish().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read as _;

    const NOTE: &str = "# Weekly & Co <test>\n\n## Summary\n\n### Action items\n- [ ] **Mia:** send the offer\n- [x] Book the room\n\n_Written automatically._\n\n## Transcript\n\n> [!info] Recorded 2026-12-15 10:00 (1m)\n\n**[00:00:01] Mia:** Hello, see [the plan](https://example.com).\n\n**[00:00:05] Me:** One two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen.\n\n> [!info] Recorded 2026-12-15 10:30 (1m)\n\n**[00:00:02] Mia:** Back again.\n";

    #[test]
    fn writes_a_word_document_whose_parts_are_valid_xml() {
        let bytes = docx(NOTE).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut document = String::new();
        for i in 0..zip.len() {
            let mut part = zip.by_index(i).unwrap();
            let mut text = String::new();
            part.read_to_string(&mut text).unwrap();
            assert_well_formed(&text);
            if part.name().is_ok_and(|n| &*n == "word/document.xml") {
                document = text;
            }
        }
        assert!(document.contains("Weekly &amp; Co &lt;test&gt;"));
        assert!(document.contains("<w:pStyle w:val=\"Heading2\"/>"));
        assert!(document.contains("☐ ") && document.contains("☑ "));
        assert!(document.contains("<w:b/></w:rPr><w:t xml:space=\"preserve\">[00:00:01] Mia:</w:t>"));
        assert!(document.contains("<w:i/></w:rPr><w:t xml:space=\"preserve\">Written automatically.</w:t>"));
        assert!(document.contains("the plan") && !document.contains("https://example.com"));
    }

    /// Every tag closes in the right order; enough to catch broken escaping or nesting.
    fn assert_well_formed(xml: &str) {
        let tags = Regex::new(r"<(/?)([A-Za-z_:][\w:.\-]*)[^>]*?(/?)>").unwrap();
        let mut open: Vec<&str> = Vec::new();
        for c in tags.captures_iter(xml) {
            let name = c.get(2).unwrap().as_str();
            match (&c[1], &c[3]) {
                ("/", _) => assert_eq!(open.pop(), Some(name), "{xml}"),
                (_, "/") => {}
                _ => open.push(name),
            }
        }
        assert!(open.is_empty(), "unclosed {open:?}");
        for (at, _) in xml.match_indices('&') {
            assert!(["&amp;", "&lt;", "&gt;", "&quot;", "&apos;"].iter().any(|e| xml[at..].starts_with(e)), "{xml}");
        }
    }

    #[test]
    fn subtitles_shift_later_parts_and_split_long_lines() {
        let srt = subtitles(NOTE, &[60.0], false).unwrap();
        assert!(srt.starts_with("1\n00:00:01,000 --> 00:00:02,600\nMia: Hello, see the plan.\n\n"), "{srt}");
        assert!(srt.contains("00:01:02,000 --> ")); // the second part starts one minute in
        assert!(srt.contains("Me: One two") && srt.contains("Me: fifteen sixteen."));

        let vtt = subtitles(NOTE, &[60.0], true).unwrap();
        assert!(vtt.starts_with("WEBVTT\n\n00:00:01.000 --> "));
        assert!(vtt.contains("<v Mia>Back again."));

        assert!(subtitles("# Nothing said\n", &[], false).is_err());
    }

    #[test]
    fn writes_a_pdf_with_umlauts_in_a_small_embedded_font() {
        if font_files().is_none() {
            assert!(!cfg!(any(windows, target_os = "macos")), "Arial should be there");
            return;
        }
        let long = "Grüße aus Köln, Łukasz und Şahin. ".repeat(400);
        let pdf = pdf(&format!("{NOTE}\n**[00:00:09] Ich:** {long}\n- [ ] Prüfen\n")).unwrap();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-") && text.trim_end().ends_with("%%EOF"));
        assert!(text.contains("/FontFile2") && text.contains("/Identity-H"));
        assert!(text.to_uppercase().contains("<00FC>"), "ü must be copyable from the PDF"); // ToUnicode
        assert!(text.matches("/Type /Page").count() - text.matches("/Type /Pages").count() >= 2, "the long line runs onto more pages");
        assert!(pdf.len() < 150_000, "only the used letters are embedded: {} bytes", pdf.len());
    }
}
