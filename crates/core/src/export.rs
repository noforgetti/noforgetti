//! A note as a Word document, a PDF, subtitles (SRT, WebVTT) or an interview transcript for research. Each takes the note without its
//! frontmatter (`note::body`). Only what notes use is understood (headings, lists, checkboxes, quotes,
//! bold speaker labels); anything else stays plain text, so nothing gets lost.

use crate::i18n::t;
use crate::{note, spoken};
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
    for line in body.lines().map(str::trim_end) {
        // "---" separates the parts of a call; a break is all it needs.
        if line.is_empty() || line == "---" {
        } else if let Some(c) = HEADING.captures(line) {
            let kind = match c[1].len() {
                1 => Kind::Title,
                n => Kind::Heading(n as u8 - 1),
            };
            blocks.push(Block { kind, text: c[2].to_string() });
        } else if line.starts_with('>') {
            blocks.push(Block { kind: Kind::Quote, text: CALLOUT.replace(line.trim_start_matches(['>', ' ']), "").into_owned() });
        } else if let Some(c) = ITEM.captures(line) {
            let checked = c.get(2).map(|m| m.as_str().trim() != "[ ]");
            blocks.push(Block { kind: Kind::Item { indent: c[1].replace('\t', "  ").len() / 2, checked }, text: c[3].to_string() });
        } else if let Some(row) = line.strip_prefix('|').and_then(|row| row.strip_suffix('|')) {
            // A table keeps its rows; the line under its head only draws.
            if row.chars().any(|c| !"|-: ".contains(c)) {
                let cells: Vec<&str> = row.split('|').map(str::trim).collect();
                blocks.push(Block { kind: Kind::Paragraph, text: cells.join(" | ") });
            }
        } else {
            // Every line is its own, as it was typed: "Price: 4000" and "Delivery: March", or a name under a greeting.
            blocks.push(Block { kind: Kind::Paragraph, text: line.to_string() });
        }
    }
    blocks
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    Plain,
    Bold,
    Italic,
    Code,
    /// The time of a transcript line: small print next to the speaker's name.
    Muted,
}

/// A transcript line's time stays quiet and the speaker's name carries the line: the bold
/// "[00:01:02] Mia:" becomes a muted "00:01:02" and a bold "Mia:".
fn quiet_stamp(mut runs: Vec<(Style, String)>) -> Vec<(Style, String)> {
    static STAMP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[(\d{1,2}:\d{2}:\d{2})\] (.+)$").unwrap());
    let split = match runs.first() {
        Some((Style::Bold, first)) => STAMP.captures(first).map(|c| (format!("{} ", &c[1]), c[2].to_string())),
        _ => None,
    };
    if let Some((stamp, name)) = split {
        runs[0].1 = name;
        runs.insert(0, (Style::Muted, stamp));
    }
    runs
}

/// Markdown as text to paste into a mail or a chat: headings, bold and code lose their signs, tasks become list items,
/// lists stay lists.
pub fn plain_text(markdown: &str) -> String {
    let mut out = Vec::new();
    for line in markdown.lines() {
        let body = line.trim_start();
        let indent = &line[..line.len() - body.len()];
        let body = body.trim_start_matches('#').trim_start_matches("> ").trim_start_matches("[!info]").trim_start();
        let body = ["- [ ] ", "- [x] ", "- [X] ", "* "].iter().find_map(|p| body.strip_prefix(p)).map_or(body.to_string(), |rest| format!("- {rest}"));
        let text = LINK.replace_all(&body, "$1").replace("**", "").replace('`', "");
        out.push(format!("{indent}{text}").trim_end().to_string());
    }
    out.join("\n").trim().to_string()
}

/// Markdown as HTML to paste into a mail or a document: headings, lists, boxes to tick and bold names, no colours or
/// fonts of our own, so that it takes on the look of where it lands.
pub fn html(markdown: &str) -> String {
    let line = |text: &str| -> String {
        let run = |(style, text): (Style, String)| {
            let text = xml(&text);
            match style {
                Style::Plain | Style::Muted => text,
                Style::Bold => format!("<b>{text}</b>"),
                Style::Italic => format!("<i>{text}</i>"),
                Style::Code => format!("<code>{text}</code>"),
            }
        };
        runs(text).into_iter().map(run).collect()
    };
    let (mut out, mut depth) = (String::new(), 0);
    for block in blocks(markdown) {
        let wanted = if let Kind::Item { indent, .. } = block.kind { (indent + 1).min(depth + 1) } else { 0 };
        while depth != wanted {
            out.push_str(if depth < wanted { "<ul>" } else { "</ul>" });
            depth = if depth < wanted { depth + 1 } else { depth - 1 };
        }
        let text = line(&block.text);
        let _ = match block.kind {
            Kind::Title => write!(out, "<h2>{text}</h2>"),
            Kind::Heading(_) => write!(out, "<h3>{text}</h3>"),
            Kind::Quote => write!(out, "<p><i>{text}</i></p>"),
            Kind::Item { checked, .. } => write!(out, "<li>{}{text}</li>", checked.map_or("", |c| bullet(Some(c)))),
            Kind::Paragraph => write!(out, "<p>{text}</p>"),
        };
    }
    out.push_str(&"</ul>".repeat(depth));
    out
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

/// A .docx with the note's headings, lists, checkboxes and speaker labels, in the brand's typefaces
/// (embedded, so the document looks the same where they are not installed) and with the mark, the name
/// and "Page 2 of 5" in the footer.
pub fn docx(body: &str) -> Result<Vec<u8>> {
    let mut paragraphs = String::new();
    for block in blocks(body) {
        let (style, text, indent) = match block.kind {
            Kind::Title => (Some("Title"), block.text, 0),
            Kind::Heading(n) => (Some(["Heading1", "Heading2", "Heading3"][usize::from(n.clamp(1, 3)) - 1]), block.text, 0),
            Kind::Quote => (Some("Quote"), block.text, 0),
            Kind::Item { indent, .. } => (Some("ListParagraph"), block.text, indent),
            Kind::Paragraph => (None, block.text, 0),
        };
        paragraphs.push_str("<w:p>");
        if style.is_some() || indent > 0 {
            paragraphs.push_str("<w:pPr>");
            if let Some(style) = style {
                let _ = write!(paragraphs, "<w:pStyle w:val=\"{style}\"/>");
            }
            if indent > 0 {
                let _ = write!(paragraphs, "<w:ind w:left=\"{}\" w:hanging=\"300\"/>", 360 * (indent + 1));
            }
            paragraphs.push_str("</w:pPr>");
        }
        // The bullet or checkbox hangs in front; wrapped lines start under the text.
        // A round bullet as in the PDF (the brand font's is square); checkboxes come from a symbol font.
        if let Kind::Item { checked, .. } = block.kind {
            let font = if checked.is_none() { "Arial" } else { "Segoe UI Symbol" };
            let _ = write!(paragraphs, "<w:r><w:rPr><w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\"/></w:rPr><w:t>{}</w:t><w:tab/></w:r>", bullet(checked).trim_end());
        }
        for (style, run) in quiet_stamp(runs(&text)) {
            let format = match style {
                Style::Plain => "",
                Style::Bold => "<w:b/>",
                Style::Italic => "<w:i/>",
                // As in the PDF: a model name in backticks reads as plain text.
                Style::Code => "",
                Style::Muted => "<w:color w:val=\"8A8A84\"/>",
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
    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const PKG: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
    const CT: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let german = note::is_german(body);
    // Word's spelling check follows the note's language.
    let styles = STYLES.replace("{lang}", if german { "de-DE" } else { "en-US" });
    let document = format!(
        r#"{HEAD}<w:document xmlns:w="{W}" xmlns:r="{R}"><w:body>{paragraphs}<w:sectPr><w:footerReference w:type="default" r:id="rId4"/><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1417" w:right="1417" w:bottom="1134" w:left="1417" w:header="708" w:footer="567" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    );
    // The footer: the mark and the name on the left, "Page 2 of 5" at the right margin, small and gray.
    let quiet = r#"<w:rPr><w:color w:val="8A8A84"/><w:sz w:val="15"/></w:rPr>"#;
    let (page, of) = if german { ("Seite ", " von ") } else { ("Page ", " of ") };
    // A field in runs of its own, each in the footer's small gray, so Word keeps that size when it
    // fills in the number.
    let field = |code: &str| {
        let run = |inner: &str| format!("<w:r>{quiet}{inner}</w:r>");
        [
            run(r#"<w:fldChar w:fldCharType="begin"/>"#),
            run(&format!(r#"<w:instrText xml:space="preserve"> {code} </w:instrText>"#)),
            run(r#"<w:fldChar w:fldCharType="separate"/>"#),
            run("<w:t>1</w:t>"),
            run(r#"<w:fldChar w:fldCharType="end"/>"#),
        ]
        .concat()
    };
    let (cx, cy) = (86_868, 114_300); // 6.8 × 9 pt
    let footer = format!(
        r#"{HEAD}<w:ftr xmlns:w="{W}" xmlns:r="{R}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><w:p><w:pPr><w:tabs><w:tab w:val="right" w:pos="9072"/></w:tabs><w:spacing w:after="0"/></w:pPr><w:r><w:rPr><w:position w:val="-3"/></w:rPr><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{cx}" cy="{cy}"/><wp:docPr id="1" name="Noforgetti"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="1" name="mark.png"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r><w:r>{quiet}<w:t xml:space="preserve">  Noforgetti</w:t></w:r><w:r>{quiet}<w:tab/><w:t xml:space="preserve">{page}</w:t></w:r>{}<w:r>{quiet}<w:t xml:space="preserve">{of}</w:t></w:r>{}</w:p></w:ftr>"#,
        field("PAGE"),
        field("NUMPAGES")
    );
    // The brand fonts travel inside the file, obfuscated as Word does it, so they show where they are not
    // installed; the Open Font License allows it.
    let embedded = [(TEXT, "{4E0F2A61-5B3C-4D7E-8F90-1A2B3C4D5E61}"), (TEXT_BOLD, "{4E0F2A62-5B3C-4D7E-8F90-1A2B3C4D5E62}"), (HEADING, "{4E0F2A63-5B3C-4D7E-8F90-1A2B3C4D5E63}")];
    let key = |i: usize| embedded[i].1;
    let fonts = format!(
        r#"{HEAD}<w:fonts xmlns:w="{W}" xmlns:r="{R}"><w:font w:name="Hanken Grotesk"><w:family w:val="swiss"/><w:pitch w:val="variable"/><w:embedRegular r:id="rId1" w:fontKey="{}"/><w:embedBold r:id="rId2" w:fontKey="{}"/></w:font><w:font w:name="Besley"><w:family w:val="roman"/><w:pitch w:val="variable"/><w:embedRegular r:id="rId3" w:fontKey="{}"/></w:font></w:fonts>"#,
        key(0),
        key(1),
        key(2)
    );
    let font_rels: String = (1..=3).map(|i| format!(r#"<Relationship Id="rId{i}" Type="{R}/font" Target="fonts/font{i}.odttf"/>"#)).collect();

    let mut parts: Vec<(String, Vec<u8>)> = vec![
        ("[Content_Types].xml".into(), format!(r#"{HEAD}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="odttf" ContentType="application/vnd.openxmlformats-officedocument.obfuscatedFont"/><Default Extension="png" ContentType="image/png"/><Override PartName="/word/document.xml" ContentType="{CT}.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="{CT}.styles+xml"/><Override PartName="/word/fontTable.xml" ContentType="{CT}.fontTable+xml"/><Override PartName="/word/settings.xml" ContentType="{CT}.settings+xml"/><Override PartName="/word/footer1.xml" ContentType="{CT}.footer+xml"/></Types>"#).into_bytes()),
        ("_rels/.rels".into(), format!(r#"{HEAD}<Relationships xmlns="{PKG}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="word/document.xml"/></Relationships>"#).into_bytes()),
        ("word/_rels/document.xml.rels".into(), format!(r#"{HEAD}<Relationships xmlns="{PKG}"><Relationship Id="rId1" Type="{R}/styles" Target="styles.xml"/><Relationship Id="rId2" Type="{R}/fontTable" Target="fontTable.xml"/><Relationship Id="rId3" Type="{R}/settings" Target="settings.xml"/><Relationship Id="rId4" Type="{R}/footer" Target="footer1.xml"/></Relationships>"#).into_bytes()),
        ("word/_rels/fontTable.xml.rels".into(), format!(r#"{HEAD}<Relationships xmlns="{PKG}">{font_rels}</Relationships>"#).into_bytes()),
        ("word/_rels/footer1.xml.rels".into(), format!(r#"{HEAD}<Relationships xmlns="{PKG}"><Relationship Id="rId1" Type="{R}/image" Target="media/mark.png"/></Relationships>"#).into_bytes()),
        ("word/styles.xml".into(), format!("{HEAD}{styles}").into_bytes()),
        ("word/settings.xml".into(), format!(r#"{HEAD}<w:settings xmlns:w="{W}"><w:embedTrueTypeFonts/></w:settings>"#).into_bytes()),
        ("word/fontTable.xml".into(), fonts.into_bytes()),
        ("word/footer1.xml".into(), footer.into_bytes()),
        ("word/media/mark.png".into(), MARK_PNG.to_vec()),
        ("word/document.xml".into(), document.into_bytes()),
    ];
    for (i, (font, key)) in embedded.iter().enumerate() {
        parts.push((format!("word/fonts/font{}.odttf", i + 1), obfuscated(font, key)));
    }

    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in parts {
        zip.start_file(name, options)?;
        zip.write_all(&content)?;
    }
    Ok(zip.finish()?.into_inner())
}

/// The mark for the Word footer, 76 × 100 pixels in the brand's aubergine.
const MARK_PNG: &[u8] = include_bytes!("../brand/mark.png");

/// A font as Word embeds it (ECMA-376 part 1, 17.8.1): its first 32 bytes XORed with the font key, a GUID
/// whose 16 bytes are taken in reverse order.
fn obfuscated(font: &[u8], key: &str) -> Vec<u8> {
    let hex: String = key.chars().filter(char::is_ascii_hexdigit).collect();
    let bytes: Vec<u8> = (0..16).rev().map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap_or(0)).collect();
    let mut out = font.to_vec();
    for (i, b) in out.iter_mut().take(32).enumerate() {
        *b ^= bytes[i % 16];
    }
    out
}

/// Text pasted from slides or a PDF can hold control characters, and a document with one does not open.
fn xml(text: &str) -> String {
    let text = text.replace(|c: char| c.is_control() && c != '\t' && c != '\n' || matches!(c, '\u{FFFE}' | '\u{FFFF}'), " ");
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

const STYLES: &str = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Hanken Grotesk" w:hAnsi="Hanken Grotesk" w:cs="Hanken Grotesk"/><w:color w:val="1F1F1C"/><w:sz w:val="21"/><w:lang w:val="{lang}"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:spacing w:after="200"/></w:pPr><w:rPr><w:rFonts w:ascii="Besley" w:hAnsi="Besley" w:cs="Besley"/><w:sz w:val="44"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="360" w:after="120"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:rFonts w:ascii="Besley" w:hAnsi="Besley" w:cs="Besley"/><w:sz w:val="31"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="80"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:rFonts w:ascii="Besley" w:hAnsi="Besley" w:cs="Besley"/><w:sz w:val="25"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="200" w:after="60"/><w:outlineLvl w:val="2"/></w:pPr><w:rPr><w:rFonts w:ascii="Besley" w:hAnsi="Besley" w:cs="Besley"/><w:sz w:val="22"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:basedOn w:val="Normal"/><w:pPr><w:ind w:left="200"/></w:pPr><w:rPr><w:color w:val="6B6B66"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="60"/><w:ind w:left="360" w:hanging="300"/></w:pPr></w:style></w:styles>"#;

// ---- Subtitles --------------------------------------------------------------------------------------

/// The transcript's turns: the second each starts, its speaker and its text. Times in a note count from the start of each
/// recorded part, so a part is shifted by the lengths of the ones before it (`part_lengths`, seconds, from the history).
/// Fails when the note has no transcript.
fn turns(body: &str, part_lengths: &[f64]) -> Result<Vec<(f64, String, String)>> {
    static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\*\*\[(\d{1,2}):(\d{2}):(\d{2})\] (.+?):\*\*\s*(.*)$").unwrap());
    let mut turns = Vec::new();
    let (mut part, mut offset) = (None::<usize>, 0.0);
    for raw in crate::note::whole_turns(body).lines() {
        if crate::history::begins_part(raw) {
            if let Some(p) = part {
                offset += part_lengths.get(p).copied().unwrap_or(0.0);
            }
            part = Some(part.map_or(0, |p| p + 1));
            continue;
        }
        let Some(c) = LINE.captures(raw) else { continue };
        let number = |i: usize| c[i].parse::<f64>().unwrap_or(0.0);
        let text = plain(&c[5]);
        if !text.is_empty() {
            turns.push((offset + number(1) * 3600.0 + number(2) * 60.0 + number(3), c[4].to_string(), text));
        }
    }
    if turns.is_empty() {
        bail!(t("This note has no transcript to export.", "Diese Notiz hat kein Transkript zum Exportieren."));
    }
    Ok(turns)
}

/// SRT or WebVTT cues from the transcript. With the times of the words (`heard`, counted like the turns) each cue stands
/// where it is said; without them a turn lasts until the next one starts, at most as long as reading it takes. Long turns
/// become several short cues.
pub fn subtitles(body: &str, part_lengths: &[f64], heard: &[spoken::Turn], vtt: bool) -> Result<String> {
    let turns = turns(body, part_lengths)?;
    let mut cues = if vtt { String::from("WEBVTT\n\n") } else { String::new() };
    let mut number = 0;
    for (i, (start, speaker, text)) in turns.iter().enumerate() {
        let words: Vec<&str> = text.split_whitespace().collect();
        let next = turns.get(i + 1).map(|(next, ..)| *next).filter(|next| next > start);
        // About 2.5 words a second, at least 1.5 s, never into the next line.
        let end = (start + (words.len() as f64 / 2.5).max(1.5)).min(next.unwrap_or(f64::MAX));
        let times = if heard.is_empty() { Vec::new() } else { spoken::times(text, *start, next.unwrap_or(start + 90.0), heard) };
        const PER_CUE: usize = 14;
        let parts = words.len().div_ceil(PER_CUE);
        for p in 0..parts {
            let (first, after) = (p * PER_CUE, ((p + 1) * PER_CUE).min(words.len()));
            let (from, to) = if times.is_empty() {
                (start + (end - start) * p as f64 / parts as f64, start + (end - start) * (p + 1) as f64 / parts as f64)
            } else {
                // It stays a moment longer than it is heard, but not into the next one.
                let over = times[after - 1] + spoken::length(words[after - 1]) + 0.5;
                (times[first], over.min(times.get(after).copied().unwrap_or(over)).max(times[first] + 0.5))
            };
            let chunk = words[first..after].join(" ");
            number += 1;
            if vtt {
                let _ = write!(cues, "{} --> {}\n<v {speaker}>{chunk}\n\n", stamp(from, '.'), stamp(to, '.'));
            } else {
                let _ = write!(cues, "{number}\n{} --> {}\n{speaker}: {chunk}\n\n", stamp(from, ','), stamp(to, ','));
            }
        }
    }
    Ok(cues)
}

/// The transcript alone in the form that programs for qualitative research read (MAXQDA, ATLAS.ti, f4, QualCoder) and that
/// the usual rules for transcripts ask for: a paragraph per turn that starts with the speaker and ends with the time.
/// Pauses are not marked: in noise, words nobody understood look the same. Markdown for `docx`.
pub fn interview(body: &str, part_lengths: &[f64], heard: &[spoken::Turn]) -> Result<String> {
    let turns = turns(body, part_lengths)?;
    let mut out = String::new();
    if let Some(title) = body.lines().find(|line| line.starts_with("# ")) {
        let _ = write!(out, "{title}\n\n");
    }
    for info in body.lines().filter_map(|line| line.strip_prefix("> [!info] ")) {
        // Without a colon: those programs take what stands before one for a speaker.
        let _ = write!(out, "> {}\n\n", info.replace(':', "."));
    }
    for (i, (start, speaker, text)) in turns.iter().enumerate() {
        let next = turns.get(i + 1).map_or(start + 90.0, |(next, ..)| *next);
        let last = text.split_whitespace().last().unwrap_or_default();
        let over = spoken::times(text, *start, next, heard).last().map_or(*start, |at| at + spoken::length(last)) as u64;
        let _ = write!(out, "**{speaker}:** {text} [{:02}:{:02}:{:02}]\n\n", over / 3600, over / 60 % 60, over % 60);
    }
    Ok(out)
}

fn stamp(seconds: f64, separator: char) -> String {
    let ms = (seconds.max(0.0) * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}{separator}{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

fn plain(text: &str) -> String {
    LINK.replace_all(text, "$1").replace("**", "").replace("__", "").replace('`', "").trim().to_string()
}

// ---- PDF --------------------------------------------------------------------------------------------

/// The brand's typefaces, built into the program (SIL Open Font License; the licences lie next to the
/// files): Hanken Grotesk for the text, its semibold for speaker labels and bold words, Besley for the
/// title and headings, as on the website.
/// The app's window is set in the same one, so it looks the same on every system.
pub const TYPEFACE: &str = "Hanken Grotesk";
pub const TYPEFACE_FILES: [&[u8]; 4] = [TEXT, include_bytes!("../brand/hanken-grotesk-medium.ttf"), include_bytes!("../brand/hanken-grotesk-semibold.ttf"), TEXT_BOLD];
const TEXT: &[u8] = include_bytes!("../brand/hanken-grotesk-regular.ttf");
const TEXT_BOLD: &[u8] = include_bytes!("../brand/hanken-grotesk-bold.ttf");
const HEADING: &[u8] = include_bytes!("../brand/besley-regular.ttf");
const F_BOLD: usize = 1;
const F_HEADING: usize = 2;
/// The system's fonts for other scripts, when there are any.
const F_OTHER: usize = 3;

/// A PDF of the note on A4 in the brand's typefaces, with the mark, the name and the page number at the
/// foot of each page. Only the letters used are embedded, so the file stays small. A word in a script the
/// brand fonts lack (Cyrillic, Greek, …) is set in the system's sans-serif font instead.
pub fn pdf(body: &str) -> Result<Vec<u8>> {
    let mut data: Vec<std::borrow::Cow<[u8]>> = vec![TEXT.into(), TEXT_BOLD.into(), HEADING.into()];
    if let Some([regular, bold]) = font_files().and_then(|[a, b]| Some([std::fs::read(a).ok()?, std::fs::read(b).ok()?])) {
        data.extend([regular.into(), bold.into()]);
    }
    let faces = data.iter().map(|d| ttf_parser::Face::parse(d, 0).context("unreadable font")).collect::<Result<Vec<_>>>()?;
    // Letters without a glyph would vanish without a word, and joined or right-to-left scripts come out wrong. Word sets
    // them all. A missing emoji is no reason to refuse.
    if body.chars().any(|c| c.is_alphabetic() && (woven(c) || !faces.iter().any(|f| f.glyph_index(c).is_some()))) {
        return Err(anyhow!(t(
            "The PDF cannot show the script of this conversation. Export it to Word instead; there you can also save it as a PDF.",
            "Die Schrift dieses Gesprächs kann das PDF nicht zeigen. Exportiere es stattdessen nach Word, dort lässt es sich auch als PDF speichern."
        )));
    }
    let mut layout = Layout::new(faces);
    let blocks = blocks(body);
    for block in &blocks {
        layout.block(block);
    }
    let title = blocks.iter().find(|b| b.kind == Kind::Title).map_or("", |b| b.text.as_str());
    layout.finish(&data, &plain(title), note::is_german(body))
}

/// Letters that change with their neighbours or run from right to left: Hebrew, Arabic and the scripts of India, Thailand
/// and Laos.
fn woven(c: char) -> bool {
    matches!(c, '\u{590}'..='\u{8FF}' | '\u{900}'..='\u{EFF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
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
    faces: Vec<ttf_parser::Face<'a>>,
    glyphs: Vec<GlyphRemapper>,
    /// Per font and new glyph id: its width (1/1000 em) and the character it shows, for copying text out
    /// of the PDF.
    metrics: Vec<Vec<(f32, Option<char>)>>,
    pages: Vec<Content>,
    content: Content,
    y: f32,
}

impl<'a> Layout<'a> {
    fn new(faces: Vec<ttf_parser::Face<'a>>) -> Self {
        let metrics = faces.iter().map(|face| vec![(advance(face, 0), None)]).collect();
        let glyphs = faces.iter().map(|_| GlyphRemapper::new()).collect();
        Self { faces, glyphs, metrics, pages: Vec::new(), content: Content::new(), y: PAGE.1 - MARGIN }
    }

    fn block(&mut self, block: &Block) {
        let (size, heading, before, after, indent) = match block.kind {
            Kind::Title => (22.0, true, 0.0, 10.0, 0.0),
            Kind::Heading(1) => (15.5, true, 16.0, 5.0, 0.0),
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

        // A list item's bullet or checkbox hangs in front, and its wrapped lines start under the text.
        let (text, mark) = match block.kind {
            Kind::Item { checked, .. } => (block.text.clone(), Some(checked)),
            _ => (block.text.clone(), None),
        };
        let mut pieces = Vec::new();
        for (style, run) in quiet_stamp(runs(&text)) {
            let font = if heading { F_HEADING } else { usize::from(style == Style::Bold) };
            let gray = block.kind == Kind::Quote || matches!(style, Style::Italic | Style::Muted);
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
                match mark {
                    Some(Some(done)) => self.checkbox(MARGIN + indent, self.y, size, done),
                    Some(None) => self.bullet(MARGIN + indent, self.y, size),
                    None => {}
                }
            }
            self.line(&line, x, self.y, size);
        }
        self.y -= after;
    }

    fn piece(&mut self, font: usize, text: &str, size: f32, space: bool, gray: bool) -> Piece {
        let missing = text.chars().any(|c| !c.is_whitespace() && self.faces[font].glyph_index(c).is_none());
        let font = if missing && self.faces.len() > F_OTHER { F_OTHER + usize::from(font != 0) } else { font };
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
        text(&mut self.content, pieces, x, y, size);
    }

    fn bullet(&mut self, x: f32, y: f32, size: f32) {
        let (r, cx, cy) = (size * 0.12, x + size * 0.3, y + size * 0.33);
        // A circle from four Bézier arcs.
        let k = r * 0.5523;
        self.content.set_fill_gray(0.11);
        self.content.move_to(cx + r, cy);
        self.content.cubic_to(cx + r, cy + k, cx + k, cy + r, cx, cy + r);
        self.content.cubic_to(cx - k, cy + r, cx - r, cy + k, cx - r, cy);
        self.content.cubic_to(cx - r, cy - k, cx - k, cy - r, cx, cy - r);
        self.content.cubic_to(cx + k, cy - r, cx + r, cy - k, cx + r, cy);
        self.content.fill_nonzero();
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
        self.pages.push(std::mem::replace(&mut self.content, Content::new()));
        self.y = PAGE.1 - MARGIN;
    }

    /// The foot of every page: the mark and the name on the left, "Page 2 of 5" on the right, small and
    /// quiet, below the bottom margin.
    fn footers(&mut self, german: bool) -> Vec<Vec<u8>> {
        const SIZE: f32 = 7.5;
        let y = MARGIN * 0.5;
        let total = self.pages.len();
        let name = self.piece(0, "Noforgetti", SIZE, false, true);
        let numbers: Vec<Piece> = (1..=total)
            .map(|n| {
                let label = if german { format!("Seite {n} von {total}") } else { format!("Page {n} of {total}") };
                self.piece(0, &label, SIZE, false, true)
            })
            .collect();
        let pages = std::mem::take(&mut self.pages);
        pages
            .into_iter()
            .zip(numbers)
            .map(|(mut content, number)| {
                mark(&mut content, MARGIN, y - 1.5, 9.0);
                text(&mut content, std::slice::from_ref(&name), MARGIN + 12.0, y, SIZE);
                text(&mut content, std::slice::from_ref(&number), PAGE.0 - MARGIN - number.width, y, SIZE);
                content.finish().into_vec()
            })
            .collect()
    }

    fn finish(mut self, data: &[std::borrow::Cow<[u8]>], title: &str, german: bool) -> Result<Vec<u8>> {
        self.new_page();
        let streams = self.footers(german);
        // Only fonts that set a letter are written; the fallback fonts mostly stay out.
        let used: Vec<usize> = (0..self.faces.len()).filter(|&i| self.metrics[i].len() > 1).collect();
        let mut next = 0;
        let mut id = || {
            next += 1;
            Ref::new(next)
        };
        let (catalog, tree, info) = (id(), id(), id());
        let fonts: Vec<(usize, [Ref; 5])> = used.iter().map(|&i| (i, [id(), id(), id(), id(), id()])).collect();
        let pages: Vec<(Ref, Ref)> = streams.iter().map(|_| (id(), id())).collect();

        let mut pdf = Pdf::new();
        pdf.catalog(catalog).pages(tree);
        pdf.pages(tree).kids(pages.iter().map(|p| p.0)).count(pages.len() as i32);
        pdf.document_info(info).title(TextStr(title)).producer(TextStr("Noforgetti"));
        for ((page, content), stream) in pages.iter().zip(&streams) {
            let mut writer = pdf.page(*page);
            writer.parent(tree).media_box(Rect::new(0.0, 0.0, PAGE.0, PAGE.1)).contents(*content);
            let mut resources = writer.resources();
            let mut names = resources.fonts();
            for (i, refs) in &fonts {
                names.pair(Name(format!("F{i}").as_bytes()), refs[0]);
            }
            names.finish();
            resources.finish();
            writer.finish();
            pdf.stream(*content, &deflate(stream)).filter(Filter::FlateDecode);
        }

        let system = SystemInfo { registry: Str(b"Adobe"), ordering: Str(b"Identity"), supplement: 0 };
        for (i, [type0, cid, descriptor, file, cmap]) in fonts {
            let face = &self.faces[i];
            let scale = 1000.0 / f32::from(face.units_per_em());
            // A subset's name starts with a six-letter tag, so viewers do not take it for the whole font.
            let name = format!("NFRGT{}+{}", char::from(b'A' + i as u8), postscript_name(face));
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
                .stem_v(if i == F_BOLD || i == F_OTHER + 1 { 120.0 } else { 80.0 })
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

/// One line of text: each piece in its font, gray for quotes and italics, near-black otherwise.
fn text(content: &mut Content, pieces: &[Piece], x: f32, y: f32, size: f32) {
    content.begin_text();
    content.set_text_matrix([1.0, 0.0, 0.0, 1.0, x, y]);
    let mut state = None;
    for piece in pieces {
        if state != Some((piece.font, piece.gray)) {
            content.set_font(Name(format!("F{}", piece.font).as_bytes()), size);
            content.set_fill_gray(if piece.gray { 0.42 } else { 0.11 });
            state = Some((piece.font, piece.gray));
        }
        content.show(Str(&piece.glyphs));
    }
    content.end_text();
}

/// The Noforgetti mark, four rounded bars in the brand's aubergine, `height` points tall with its foot at
/// `y`. The same bars as the app icon, drawn as round-capped strokes on a 24-unit grid.
fn mark(content: &mut Content, x: f32, y: f32, height: f32) {
    const BARS: [(f32, f32, f32); 4] = [(5.6, 7.5, 16.5), (9.8, 4.2, 19.8), (14.2, 2.0, 22.0), (18.4, 7.5, 16.5)];
    let s = height / 20.0;
    content.save_state();
    content.set_stroke_rgb(0x36 as f32 / 255.0, 0x23 as f32 / 255.0, 0x44 as f32 / 255.0);
    content.set_line_width(2.4 * s);
    content.set_line_cap(pdf_writer::types::LineCapStyle::RoundCap);
    for (cx, top, bottom) in BARS {
        let px = x + (cx - 4.4) * s;
        content.move_to(px, y + (22.0 - bottom + 1.2) * s);
        content.line_to(px, y + (22.0 - top - 1.2) * s);
    }
    content.stroke();
    content.restore_state();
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
    fn plain_text_for_a_mail_has_no_markdown_signs() {
        let md = "### Summary\n\n- **SOS:** call [Mia](https://x.y) back\n  - `now`\n- [ ] Jonas: send the offer\n\n> [!info] Recorded 2026-12-15 10:00\n\n**[00:12] Me:** 3 * 4 = 12\n";
        assert_eq!(plain_text(md), "Summary\n\n- SOS: call Mia back\n  - now\n- Jonas: send the offer\n\nRecorded 2026-12-15 10:00\n\n[00:12] Me: 3 * 4 = 12");
    }

    #[test]
    fn html_for_a_mail_keeps_headings_lists_and_bold() {
        let md = "### Aufgaben\n\n- [ ] **Mia:** 5 < 6 & mehr\n  - `jetzt`\n- [x] fertig\n\n**[00:00:12] Ich:** Hallo\n";
        assert_eq!(html(&md.replace("  - `", "\t- `")), html(md), "Obsidian indents with a tab");
        assert_eq!(
            html(md),
            "<h3>Aufgaben</h3><ul><li>☐ <b>Mia:</b> 5 &lt; 6 &amp; mehr</li><ul><li><code>jetzt</code></li></ul><li>☑ fertig</li></ul><p><b>[00:00:12] Ich:</b> Hallo</p>"
        );
    }

    #[test]
    fn writes_a_word_document_whose_parts_are_valid_xml() {
        let bytes = docx(NOTE).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut document = String::new();
        for i in 0..zip.len() {
            let mut part = zip.by_index(i).unwrap();
            let name = part.name().map(|n| n.to_string()).unwrap_or_default();
            if name.ends_with(".odttf") || name.ends_with(".png") {
                let mut bytes = Vec::new();
                part.read_to_end(&mut bytes).unwrap();
                if name == "word/fonts/font1.odttf" {
                    assert_eq!(obfuscated(&bytes, "{4E0F2A61-5B3C-4D7E-8F90-1A2B3C4D5E61}"), TEXT, "the font comes back with its key");
                }
                continue;
            }
            let mut text = String::new();
            part.read_to_string(&mut text).unwrap();
            assert_well_formed(&text);
            if part.name().is_ok_and(|n| &*n == "word/document.xml") {
                document = text;
            }
        }
        assert!(document.contains("Weekly &amp; Co &lt;test&gt;"));
        assert!(document.contains("<w:pStyle w:val=\"Heading2\"/>"));
        assert!(document.contains("<w:t>☐</w:t><w:tab/>") && document.contains("<w:t>☑</w:t><w:tab/>"));
        assert!(document.contains("<w:color w:val=\"8A8A84\"/></w:rPr><w:t xml:space=\"preserve\">00:00:01 </w:t>"), "the time stays quiet");
        assert!(document.contains("<w:b/></w:rPr><w:t xml:space=\"preserve\">Mia:</w:t>"));
        assert!(document.contains("r:id=\"rId4\""), "the footer");
        assert_eq!(zip.len(), 14, "content types, rels, styles, settings, fonts, footer, mark, document");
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
        let srt = subtitles(NOTE, &[60.0], &[], false).unwrap();
        assert!(srt.starts_with("1\n00:00:01,000 --> 00:00:02,600\nMia: Hello, see the plan.\n\n"), "{srt}");
        assert!(srt.contains("00:01:02,000 --> ")); // the second part starts one minute in
        assert!(srt.contains("Me: One two") && srt.contains("Me: fifteen sixteen."));

        let vtt = subtitles(NOTE, &[60.0], &[], true).unwrap();
        assert!(vtt.starts_with("WEBVTT\n\n00:00:01.000 --> "));
        assert!(vtt.contains("<v Mia>Back again."));

        // With the times of the words each cue stands where it is said.
        let heard = [spoken::Turn { text: "Hello, see the plan.".into(), words: vec![1.4, 2.0, 2.2, 3.1] }];
        let srt = subtitles(NOTE, &[60.0], &heard, false).unwrap();
        assert!(srt.starts_with("1\n00:00:01,400 --> 00:00:03,925\nMia: Hello, see the plan.\n\n"), "{srt}");

        // A box of the user's own above the transcript begins no part.
        let boxed = NOTE.replacen("> [!info]", "> [!info] Deadline Friday\n\n> [!info]", 1);
        assert_ne!(boxed, NOTE);
        assert!(subtitles(&boxed, &[60.0], &[], false).unwrap().starts_with("1\n00:00:01,000 --> 00:00:02,600\n"));

        assert!(subtitles("# Nothing said\n", &[], &[], false).is_err());
    }

    #[test]
    fn an_interview_names_the_speaker_first_and_ends_each_turn_with_its_time() {
        let note = "# Interview\n\n## Zusammenfassung\n\nNicht dabei.\n\n## Transkript\n\n> [!info] Aufgenommen 2026-12-15 10:00\u{2013}10:01 (1m) \u{b7} lokal transkribiert mit `Parakeet`\n\n**[00:00:01] I:** Wie wohnen Sie?\n\n**[00:00:07] B1:** Ich wohne allein.\n";
        let heard = [spoken::Turn { text: "Wie wohnen Sie?".into(), words: vec![1.0, 1.3, 1.8] }, spoken::Turn { text: "Ich wohne allein.".into(), words: vec![7.1, 7.4, 9.8] }];
        assert_eq!(
            interview(note, &[], &heard).unwrap(),
            "# Interview\n\n> Aufgenommen 2026-12-15 10.00\u{2013}10.01 (1m) \u{b7} lokal transkribiert mit `Parakeet`\n\n**I:** Wie wohnen Sie? [00:00:02]\n\n**B1:** Ich wohne allein. [00:00:10]\n\n"
        );
        assert!(interview("# Nichts\n", &[], &[]).is_err());
    }

    #[test]
    fn a_script_the_pdf_cannot_show_is_refused_and_an_emoji_is_not() {
        let _english = crate::i18n::test_language(false);
        for said in ["今日は予算の話です。", "مرحبا", "नमस्ते"] {
            let refused = pdf(&format!("{NOTE}\n**[00:00:09] Mia:** {said}\n")).unwrap_err().to_string();
            assert!(refused.contains("Word"), "{said}: {refused}");
        }
        assert!(pdf(&format!("{NOTE}\n**[00:00:09] Mia:** Super 😀 ✓\n")).is_ok());
    }

    #[test]
    fn writes_a_pdf_in_the_brand_fonts_with_umlauts_and_other_scripts() {
        let long = "Grüße aus Köln, Łukasz und Şahin. ".repeat(400);
        let pdf = pdf(&format!("{NOTE}\n**[00:00:09] Ich:** {long} Привет.\n- [ ] Prüfen\n")).unwrap();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-") && text.trim_end().ends_with("%%EOF"));
        assert!(text.contains("/FontFile2") && text.contains("/Identity-H"));
        assert!(text.contains("+HankenGrotesk-Regular") && text.contains("+HankenGrotesk-Bold") && text.contains("+Besley-Regular"), "the brand fonts");
        assert!(text.to_uppercase().contains("<00FC>"), "ü must be copyable from the PDF"); // ToUnicode
        if font_files().is_some() {
            assert!(text.to_uppercase().contains("<041F>"), "Cyrillic comes from the system font");
        }
        assert!(text.matches("/Type /Page").count() - text.matches("/Type /Pages").count() >= 2, "the long line runs onto more pages");
        assert!(pdf.len() < 150_000, "only the used letters are embedded: {} bytes", pdf.len());
    }
}
