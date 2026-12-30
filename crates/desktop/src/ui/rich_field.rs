//! The field in which a piece of a note is edited. It looks like the page one reads: headings are bold, a point has its dot
//! and a task its box, and no sign of Markdown is to be seen. What stands where is worked out in `rich`.

use super::rich::{self, BULLET, DONE, Kind, Mark, Rich, TODO, Typed};
use super::widgets::Field as _;
use crate::theme::scaled;
use gpui_kit::component::input::{InlineToken, InlineTokenClickEvent, InlineTokenContext, InputContent, InputEvent, TextDecoration, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

pub struct RichField {
    input: Entity<TextareaState>,
    rich: Rich,
    /// The marks each text had, so that "undo" brings them back with the words.
    seen: HashMap<String, Vec<Mark>>,
    /// Whether what is typed next, at this place, is bold: the user has pressed the button there.
    pen: Option<(usize, bool)>,
    /// The marks of the text this field is about to put in by itself.
    next: Option<Vec<Mark>>,
    /// Where the cursor was last.
    at: usize,
    label: SharedString,
    _subs: Vec<Subscription>,
}

pub enum FieldEvent {
    /// The user has changed something.
    Changed,
    /// The cursor stands somewhere else.
    Moved,
}
impl EventEmitter<FieldEvent> for RichField {}

impl Focusable for RichField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl RichField {
    pub fn new(markdown: &str, label: &str, hint: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // As high as its text: the page scrolls, not the field.
        let input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 100_000).placeholder(hint.to_string()));
        let subs = vec![cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::Change => this.changed(window, cx),
            // With Shift the list does not go on.
            InputEvent::PressEnter { shift: false, secondary: false } => this.entered(window, cx),
            _ => {}
        }), cx.observe(&input, |this, input, cx| {
            let at = input.read(cx).cursor();
            if std::mem::replace(&mut this.at, at) != at {
                cx.emit(FieldEvent::Moved);
                cx.notify();
            }
        })];
        let mut field = Self { input, rich: Rich::default(), seen: HashMap::new(), pen: None, next: None, at: 0, label: label.to_string().into(), _subs: subs };
        field.show(markdown, window, cx);
        field
    }

    /// Puts another text in; "undo" does not go back behind it.
    pub fn show(&mut self, markdown: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.rich = Rich::read(markdown);
        self.seen.clear();
        self.pen = None;
        let text = self.rich.text.clone();
        self.input.update(cx, |input, cx| input.set_value(text, window, cx));
        self.draw(cx);
    }

    /// As Markdown. What nobody touched stays as it is in `before`.
    pub fn write(&self, before: &str) -> String {
        self.rich.write(before)
    }

    /// Where the cursor blinks in the window.
    pub fn cursor(&self, cx: &App) -> Option<Bounds<Pixels>> {
        self.input.read(cx).cursor_layout().map(|(bounds, _)| bounds)
    }

    fn selected(&self, cx: &App) -> Range<usize> {
        let selected = self.input.read(cx).selected_range();
        // A letter just typed is in the field before it is in `rich`: the same place may be past its end, or inside an "ü".
        let at = |at: usize| self.rich.text.floor_char_boundary(at);
        at(selected.start)..at(selected.end)
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (text, cursor, composing) = self.input.read_with(cx, |input, _| (input.value(), input.cursor(), input.is_composing()));
        if text.as_ref() == self.rich.text {
            return;
        }
        let old = self.rich.clone();
        let before = old.text.len();
        self.seen.insert(old.text.clone(), old.marks.clone());
        // Typed right where the button was pressed, and on from there.
        self.pen = self.pen.filter(|(at, _)| cursor > *at && before + cursor - at == text.len()).map(|(_, bold)| (cursor, bold));
        if let Some(marks) = self.next.take() {
            self.rich = Rich { text: text.to_string(), marks };
        } else if let Some(marks) = self.seen.get(text.as_ref()) {
            self.rich = Rich { text: text.to_string(), marks: marks.clone() };
        } else {
            self.rich.follow(&text, cursor, self.pen.map(|(_, bold)| bold));
            // Signs that have just come, by the keyboard or all at once from a dictation. Whoever takes that back means them.
            let start = self.rich.line_at(cursor).start;
            let typed = text.len() > before && start <= before && old.text.is_char_boundary(start);
            if typed && old.typed_sign(start).is_none() && let Some((range, what)) = self.rich.typed_sign(cursor) {
                self.draw(cx);
                return self.take_sign(range, what, window, cx);
            }
            let mut new = self.rich.clone();
            // Not between the keys of one Chinese word: the field still has to replace what it shows.
            if typed && !composing && let Some(at) = new.sign_first(cursor) {
                self.draw(cx);
                return self.put(new, at..at, window, cx);
            }
            if typed && text[..cursor].ends_with("**") && let Some(at) = new.take_stars(cursor) {
                self.draw(cx);
                self.put(new, at..at, window, cx);
                // What follows is not bold any more.
                self.pen = Some((at, false));
                return;
            }
        }
        self.draw(cx);
        cx.emit(FieldEvent::Changed);
    }

    /// "- " and the like at the start of a line, typed out of habit.
    fn take_sign(&mut self, range: Range<usize>, what: Typed, window: &mut Window, cx: &mut Context<Self>) {
        let mut new = self.rich.clone();
        let cursor = self.selected(cx).end.max(range.end);
        new.splice(range.clone(), "", None);
        let at = cursor - range.len()..cursor - range.len();
        let selected = match what {
            Typed::Heading if new.is_heading(at.start) => at,
            Typed::Heading => new.toggle_heading(at),
            Typed::List(sign) => new.toggle_list(at, sign),
        };
        self.put(new, selected, window, cx);
    }

    /// Enter: a list goes on in the next line, or ends when its line is empty.
    fn entered(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.changed(window, cx);
        let at = self.input.read(cx).cursor();
        if let Some((range, with)) = self.rich.next_line(at) {
            let mut new = self.rich.clone();
            let at = range.start + with.len();
            new.splice(range, &with, None);
            self.put(new, at..at, window, cx);
        }
    }

    /// Puts `new` in the place of what is there, as one step that can be undone.
    fn put(&mut self, new: Rich, selected: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let (old, text) = (self.rich.text.clone(), new.text.clone());
        if old == text {
            self.rich = new;
            self.seen.insert(text, self.rich.marks.clone());
        } else {
            let above: usize = old.chars().zip(text.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
            let below: usize = old[above..].chars().rev().zip(text[above..].chars().rev()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
            let (range, with) = (above..old.len() - below, text[above..text.len() - below].to_string());
            self.next = Some(new.marks);
            self.input.update(cx, |input, cx| {
                // Half of a box may be what changes, and a box can only be replaced whole.
                let _ = input.set_tokens(InputContent::new(old), cx);
                input.set_selected_range(range, cx);
                input.replace(with, window, cx);
            });
            self.changed(window, cx);
        }
        self.draw(cx);
        self.input.update(cx, |input, cx| input.set_selected_range(selected, cx));
        cx.emit(FieldEvent::Changed);
    }

    /// Dots, boxes and bold words, for the text as it is now.
    fn draw(&mut self, cx: &mut Context<Self>) {
        let mut content = InputContent::new(self.rich.text.clone());
        for line in self.rich.lines() {
            if let Some((sign, start)) = self.rich.list_sign(line.start).map(|sign| (sign, line.start + self.rich.text[line.clone()].find(sign).unwrap_or(0))) {
                match content.clone().with_token(start..start + sign.len(), InlineToken::new(sign, sign)) {
                    Ok(with) => content = with,
                    Err(e) => log::warn!("a sign of a list could not be drawn: {e:?}"),
                }
            }
        }
        // Each stretch once, with everything that holds there.
        let cuts: BTreeSet<usize> = self.rich.marks.iter().flat_map(|mark| [mark.range.start, mark.range.end]).collect();
        let cuts: Vec<usize> = cuts.into_iter().collect();
        let (code, line) = (cx.theme().muted, cx.theme().muted_foreground);
        let decorations = cuts.windows(2).filter_map(|cut| {
            let mut style = HighlightStyle::default();
            for mark in self.rich.marks.iter().filter(|mark| mark.range.start <= cut[0] && mark.range.end >= cut[1]) {
                match mark.kind {
                    Kind::Heading(_) | Kind::Bold => style.font_weight = Some(FontWeight::SEMIBOLD),
                    Kind::Italic => style.font_style = Some(FontStyle::Italic),
                    Kind::Struck => style.strikethrough = Some(StrikethroughStyle { thickness: px(1.), color: Some(line) }),
                    Kind::Link(_) => style.underline = Some(UnderlineStyle { thickness: px(1.), color: Some(line), wavy: false }),
                    Kind::Code => style.background_color = Some(code),
                }
            }
            (style != HighlightStyle::default()).then(|| TextDecoration::new(cut[0]..cut[1], style))
        });
        let decorations = decorations.collect();
        self.input.update(cx, |input, cx| {
            if input.tokens() != content.tokens() {
                let _ = input.set_tokens(content, cx);
            }
            input.set_decorations(decorations, cx);
        });
        cx.notify();
    }

    pub fn is_bold(&self, cx: &App) -> bool {
        self.pen.map_or_else(|| self.rich.is_bold(&self.selected(cx)), |(_, bold)| bold)
    }

    pub fn is_heading(&self, cx: &App) -> bool {
        self.rich.is_heading(self.selected(cx).start)
    }

    /// What the line with the cursor begins with.
    pub fn list_sign(&self, cx: &App) -> Option<&'static str> {
        self.rich.list_sign(self.selected(cx).start)
    }

    pub fn bold(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.selected(cx);
        if selected.is_empty() {
            self.pen = Some((selected.start, !self.is_bold(cx)));
            return cx.notify();
        }
        let mut new = self.rich.clone();
        new.toggle_bold(selected.clone());
        self.put(new, selected, window, cx);
    }

    pub fn heading(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut new = self.rich.clone();
        let selected = new.toggle_heading(self.selected(cx));
        self.put(new, selected, window, cx);
    }

    pub fn list(&mut self, sign: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let mut new = self.rich.clone();
        let selected = new.toggle_list(self.selected(cx), sign);
        self.put(new, selected, window, cx);
    }

    /// A click on the box of a task.
    fn tick(&mut self, ev: &InlineTokenClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let sign = match self.rich.text.get(ev.range()) {
            Some(TODO) => DONE,
            Some(DONE) => TODO,
            _ => return,
        };
        let mut new = self.rich.clone();
        let selected = self.selected(cx);
        new.splice(ev.range(), sign, Some(false));
        self.put(new, selected, window, cx);
    }

    /// Text in Markdown, as assistants hand it over, arrives as what it means.
    fn paste(&mut self, item: &ClipboardItem, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(text) = item.text().filter(|text| rich::looks_like_markdown(text)) else { return false };
        let selected = self.selected(cx);
        let mut new = self.rich.clone();
        let at = new.insert(selected, Rich::read(&text));
        self.put(new, at..at, window, cx);
        true
    }
}

/// The dot of a point, or the box of a task, as the page draws them.
fn sign(token: &InlineTokenContext, cx: &App) -> AnyElement {
    let place = div().w(scaled(22.)).h(token.line_height()).flex().items_center().when(token.is_selected(), |el| el.bg(cx.theme().selection));
    let ink = cx.theme().foreground;
    if token.token().text().as_ref() == BULLET {
        return place.justify_center().pr(scaled(4.)).child(div().size(scaled(4.)).rounded_full().bg(cx.theme().muted_foreground)).into_any_element();
    }
    let done = token.token().text().as_ref() == DONE;
    let tick = div().size(scaled(15.)).flex().items_center().justify_center().rounded(px(4.)).border_1().cursor_pointer();
    let tick = if done { tick.bg(ink).border_color(ink).child(Icon::new(IconName::Check).xsmall().text_color(cx.theme().background)) } else { tick.border_color(cx.theme().muted_foreground) };
    place.child(tick).into_any_element()
}

impl Render for RichField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (tick, paste) = (cx.entity().downgrade(), cx.entity().downgrade());
        let field = Textarea::new(&self.input)
            .field(cx)
            .appearance(false)
            .p_0()
            .text_size(scaled(15.))
            .line_height(scaled(24.))
            .aria_label(self.label.clone())
            .token(|token, _, cx| sign(token, cx))
            .on_token_click(move |ev, window, cx| {
                let _ = tick.update(cx, |this, cx| this.tick(ev, window, cx));
            })
            .on_paste(move |item, window, cx| paste.update(cx, |this, cx| this.paste(item, window, cx)).unwrap_or(false));
        // The field has margins of its own; its words stand where those of the page do.
        div().mx(px(-10.)).my(px(-8.)).child(field)
    }
}
