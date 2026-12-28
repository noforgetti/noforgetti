//! Copies text so that it keeps its headings, lists and bold names where the other program can show them (Outlook,
//! Word, Teams), and arrives as clean text everywhere else.

use gpui_kit::{App, ClipboardItem};
use noforgetti_core::export;

/// Copies plain text and says so.
pub fn copy_text(text: String, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    say_copied(cx);
}

/// Copies Markdown with its formatting and says so.
pub fn copy_formatted(markdown: &str, cx: &mut App) {
    copy_markdown(markdown, cx);
    say_copied(cx);
}

fn say_copied(cx: &mut App) {
    crate::app::model(cx).update(cx, |m, cx| {
        m.say(crate::app::Tone::Success, noforgetti_core::i18n::t("Copied", "Kopiert"));
        cx.notify();
    });
}

pub fn copy_markdown(markdown: &str, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(export::plain_text(markdown)));
    #[cfg(any(windows, target_os = "macos"))]
    if !add_html(&export::html(markdown)) {
        log::warn!("the copied text has no formatting");
    }
}

/// Puts the formatted text beside the plain one that was just copied.
#[cfg(windows)]
fn add_html(html: &str) -> bool {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    let mut data = clipboard_html(html).into_bytes();
    data.push(0);
    let name: Vec<u16> = "HTML Format\0".encode_utf16().collect();
    // Safety: the block is ours until SetClipboardData takes it; only then it is not freed here.
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        let block = GlobalAlloc(GMEM_MOVEABLE, data.len());
        let at = if block.is_null() { std::ptr::null_mut() } else { GlobalLock(block) };
        let mut done = false;
        if !at.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), at.cast::<u8>(), data.len());
            GlobalUnlock(block);
            done = !SetClipboardData(RegisterClipboardFormatW(name.as_ptr()), block).is_null();
        }
        if !done && !block.is_null() {
            GlobalFree(block);
        }
        CloseClipboard();
        done
    }
}

#[cfg(target_os = "macos")]
fn add_html(html: &str) -> bool {
    add_html_to(&objc2_app_kit::NSPasteboard::generalPasteboard(), html)
}

#[cfg(target_os = "macos")]
fn add_html_to(board: &objc2_app_kit::NSPasteboard, html: &str) -> bool {
    // Without the word about the letters some programs read them as Latin 1.
    let page = format!("<html><head><meta charset=\"utf-8\"></head><body>{html}</body></html>");
    // SAFETY: a constant of the framework.
    let kind = unsafe { objc2_app_kit::NSPasteboardTypeHTML };
    // SAFETY: nobody is asked to deliver anything later.
    unsafe { board.addTypes_owner(&objc2_foundation::NSArray::from_slice(&[kind]), None) };
    board.setString_forType(&objc2_foundation::NSString::from_str(&page), kind)
}

/// The form Windows wants: a header that says at which byte the page and the copied part of it start and end.
#[cfg(any(windows, test))]
fn clipboard_html(html: &str) -> String {
    const BEFORE: &str = "<html><body>\r\n<!--StartFragment-->";
    const AFTER: &str = "<!--EndFragment-->\r\n</body></html>";
    let header = |page: usize, start: usize, end: usize, last: usize| {
        format!("Version:0.9\r\nStartHTML:{page:010}\r\nEndHTML:{last:010}\r\nStartFragment:{start:010}\r\nEndFragment:{end:010}\r\n")
    };
    let page = header(0, 0, 0, 0).len();
    let start = page + BEFORE.len();
    let end = start + html.len();
    format!("{}{BEFORE}{html}{AFTER}", header(page, start, end, end + AFTER.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_points_at_the_copied_part() {
        let html = "<p>Müller: 5 €</p>";
        let data = clipboard_html(html);
        let number = |name: &str| data.lines().find_map(|l| l.strip_prefix(name)).unwrap().parse::<usize>().unwrap();
        assert_eq!(&data[number("StartFragment:")..number("EndFragment:")], html);
        assert!(data[number("StartHTML:")..].starts_with("<html>") && number("EndHTML:") == data.len());
    }

    #[test]
    #[ignore = "writes to the real clipboard"]
    #[cfg(windows)]
    fn the_clipboard_takes_the_formatted_text() {
        assert!(add_html("<p>Müller</p>"));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn the_clipboard_has_the_text_plain_and_formatted() {
        use objc2_app_kit::{NSPasteboard, NSPasteboardTypeHTML, NSPasteboardTypeString};
        // One of the test's own: that of the user stays as it is.
        let board = NSPasteboard::pasteboardWithUniqueName();
        // SAFETY: constants of the framework.
        let (plain, html) = unsafe { (NSPasteboardTypeString, NSPasteboardTypeHTML) };
        board.clearContents();
        assert!(board.setString_forType(&objc2_foundation::NSString::from_str("Müller"), plain));
        assert!(add_html_to(&board, "<b>Müller</b>"));
        assert_eq!(board.stringForType(plain).unwrap().to_string(), "Müller");
        assert!(board.stringForType(html).unwrap().to_string().contains("<b>Müller</b>"));
    }
}
