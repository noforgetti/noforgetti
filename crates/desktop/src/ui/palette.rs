//! The command palette (Strg + K, or the magnifier at the top left): one field that searches the conversations
//! first, then finds settings, and lists where to go and what to do, each with its shortcut.

use super::widgets::muted;
use crate::app::{self, Route};
use crate::recording as rec;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::command::{Command, CommandGroup, CommandItem, CommandState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::history::Hit;
use noforgetti_core::i18n::{german, t};
use std::cell::Cell;
use std::rc::Rc;

type Run = Rc<dyn Fn(&mut Window, &mut App)>;

/// One line of the palette: what it says, how it is found, what is shown at its end, what it does.
struct Row {
    icon: Icon,
    label: SharedString,
    /// Words it is also found by (the other language, synonyms).
    keywords: &'static str,
    /// The second line under a search hit: the passage that matched.
    detail: Option<SharedString>,
    end: End,
    run: Run,
}

enum End {
    None,
    /// A window shortcut: the modifier and the key ("Strg" "1").
    Keys(&'static str),
    Text(SharedString),
}

pub struct Palette {
    state: Entity<CommandState>,
    query: String,
    hits: Vec<Hit>,
    /// What each row does, by group and row, as last drawn; a confirmed row looks itself up here.
    runs: Vec<Vec<Run>>,
}

/// Opens the palette over the window, unless a dialog is already open.
pub fn open(window: &mut Window, cx: &mut App) {
    if window.has_active_dialog(cx) || !app::model(cx).read(cx).config.onboarding.done {
        return;
    }
    let palette = cx.new(|cx| Palette { state: cx.new(|cx| CommandState::new(window, cx)), query: String::new(), hits: Vec::new(), runs: Vec::new() });
    let first = Cell::new(true);
    window.open_dialog(cx, move |dialog, window, cx| {
        if first.replace(false) {
            let state = palette.read(cx).state.clone();
            state.update(cx, |s, cx| s.focus(window, cx));
        }
        dialog.w(px(600.)).margin_top(px(88.)).p_0().close_button(false).child(palette.clone())
    });
}

impl Palette {
    fn set_query(&mut self, query: &str, cx: &mut Context<Self>) {
        self.query = query.to_string();
        let q = query.trim().to_string();
        if q.is_empty() {
            self.hits.clear();
        } else {
            let asked = q.clone();
            let m = app::model(cx).read(cx);
            // While the folder is still being read, only the newest calls are known: this answer waits for all of them.
            let known = (!m.reading).then(|| m.entries.clone());
            let look = m.look(cx, move |history| {
                let entries = known.unwrap_or_else(|| history.entries());
                history.search_in(entries, &q)
            });
            cx.spawn(async move |this, cx| {
                let hits = look.await;
                let _ = this.update(cx, |p, cx| {
                    // Typed on meanwhile: that answer is still to come.
                    if p.query.trim() == asked {
                        p.hits = hits.into_iter().take(8).collect();
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        cx.notify();
    }

    /// The groups to show now: with nothing typed the actions, the places and the latest conversations; while
    /// typing the conversations first, then the matching actions, places and settings.
    fn groups(&self, cx: &App) -> Vec<(SharedString, Vec<Row>)> {
        let query = self.query.trim().to_lowercase();
        let found = |r: &Row| query.split_whitespace().all(|w| r.label.to_lowercase().contains(w) || r.keywords.contains(w));
        let m = app::model(cx).read(cx);
        let today = noforgetti_core::note::local_now().date();
        let conversations: Vec<Row> = if query.is_empty() {
            m.entries.iter().take(5).map(|e| conversation(&e.path, &e.title, e.app.is_some(), None, super::history::when(e.start, today))).collect()
        } else {
            self.hits
                .iter()
                .map(|h| {
                    let e = &h.entry;
                    let detail = (h.title_marks.is_empty() && !h.excerpt.is_empty()).then(|| SharedString::from(around_match(h)));
                    conversation(&e.path, &e.title, e.app.is_some(), detail, super::history::when(e.start, today))
                })
                .collect()
        };
        let actions: Vec<Row> = actions(cx).into_iter().filter(|r| found(r)).collect();
        let places: Vec<Row> = places().into_iter().filter(|r| found(r)).collect();
        let mut groups = Vec::new();
        let mut add = |title: &str, rows: Vec<Row>| {
            if !rows.is_empty() {
                groups.push((SharedString::from(title.to_string()), rows));
            }
        };
        if query.is_empty() {
            add(t("Actions", "Aktionen"), actions);
            add(t("Go to", "Gehe zu"), places);
            add(t("Latest conversations", "Letzte Gespräche"), conversations);
        } else {
            add(t("Conversations", "Gespräche"), conversations);
            add(t("Actions", "Aktionen"), actions);
            add(t("Go to", "Gehe zu"), places);
            add(t("Settings", "Einstellungen"), settings(&query));
        }
        groups
    }
}

impl Render for Palette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let groups = self.groups(cx);
        self.runs = groups.iter().map(|(_, rows)| rows.iter().map(|r| r.run.clone()).collect()).collect();
        let me = cx.entity().downgrade();
        let on_query = me.clone();
        let mut command = Command::new(&self.state)
            .large()
            .bordered(false)
            // The dialog around it is rounded; the palette's own surface follows, or its corners show past the edge.
            .rounded(cx.theme().radius_lg)
            .filterable(false)
            .max_h(px(420.))
            .placeholder(t("Search conversations, go to, do …", "Gespräche durchsuchen, hingehen, erledigen …"))
            .aria_label(t("Search conversations and commands", "Gespräche und Befehle durchsuchen"))
            .on_query(move |q, _, cx| {
                let _ = on_query.update(cx, |p, cx| p.set_query(q, cx));
            })
            .on_confirm(move |ix, window, cx| {
                let Some(run) = me.upgrade().and_then(|p| p.read(cx).runs.get(ix.section).and_then(|g| g.get(ix.row)).cloned()) else { return };
                window.close_dialog(cx);
                run(window, cx);
            })
            .empty({
                let query = self.query.trim().to_string();
                move |_, _, cx| div().py_6().w_full().text_center().child(muted(format!("{} „{query}“", t("Nothing found for", "Nichts gefunden für")), cx))
            });
        for (title, rows) in groups {
            command = command.group(CommandGroup::new().label(title).items(rows.into_iter().map(item)));
        }
        v_flex().w_full().child(command)
    }
}

fn item(r: Row) -> CommandItem {
    let Row { icon, label, detail, end, .. } = r;
    let text = label.clone();
    CommandItem::new().label(label).child(move |_, cx| {
        let muted_color = cx.theme().muted_foreground;
        h_flex()
            .flex_1()
            .min_w_0()
            .gap(px(10.))
            .items_center()
            .child(icon.clone().size_4().text_color(muted_color).flex_none())
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(Label::new(text.clone()).text_sm().truncate())
                    .when_some(detail.clone(), |el, d| el.child(Label::new(d).text_xs().text_color(muted_color).truncate())),
            )
            .child(match &end {
                End::None => div().into_any_element(),
                End::Keys(key) => keys(*key, cx).into_any_element(),
                End::Text(text) => Label::new(text.clone()).text_xs().text_color(muted_color).flex_none().into_any_element(),
            })
    })
}

/// "Strg" and the key as two small keycaps, as the shortcut reads on this system.
/// The key the window's shortcuts are held with, as it is printed on the keyboard.
pub fn modifier() -> &'static str {
    if cfg!(target_os = "macos") { "⌘" } else if german() { "Strg" } else { "Ctrl" }
}

fn keys(key: &'static str, cx: &App) -> impl IntoElement {
    let modifier = modifier();
    let cap = |text: &str| {
        div()
            .id(SharedString::from(text.to_string()))
            .min_w(px(20.))
            .px(px(5.))
            .py(px(1.))
            .rounded(px(4.))
            .bg(cx.theme().muted)
            .text_center()
            .child(Label::new(text.to_string()).text_xs().text_color(cx.theme().muted_foreground))
    };
    h_flex().flex_none().gap_1().child(cap(modifier)).child(cap(key))
}

/// The passage of a hit from a few words before the first match, so the match is on the one line shown.
fn around_match(h: &Hit) -> String {
    let text = h.excerpt.as_str();
    let Some(at) = h.excerpt_marks.first().map(|m| m.start) else { return text.to_string() };
    let from = text[..at].char_indices().rev().nth(24).map_or(0, |(i, _)| i);
    let from = text[from..at].find(' ').map_or(from, |space| from + space + 1);
    if from == 0 { text.to_string() } else { format!("…{}", &text[from..]) }
}

fn conversation(path: &std::path::Path, title: &str, call: bool, detail: Option<SharedString>, when: String) -> Row {
    let path = path.to_path_buf();
    Row {
        icon: Icon::new(if call { Lucide::AudioLines } else { Lucide::FileText }),
        label: title.to_string().into(),
        keywords: "",
        detail,
        end: End::Text(when.into()),
        run: Rc::new(move |_, cx| {
            let path = path.clone();
            app::model(cx).update(cx, |m, cx| m.open_note(path, Route::History, cx));
        }),
    }
}

fn actions(cx: &App) -> Vec<Row> {
    let recording = rec::read(cx, |c| c.active.is_some());
    vec![
        Row {
            icon: if recording { crate::filled("square") } else { Icon::new(IconName::Mic) },
            label: if recording { t("Stop recording", "Aufnahme beenden") } else { t("Start recording", "Aufnahme starten") }.into(),
            keywords: "record aufnehmen aufnahme start stop stopp beenden live",
            detail: None,
            end: End::Keys("R"),
            run: Rc::new(|_, cx| rec::toggle_from_window(cx)),
        },
        Row {
            icon: Icon::new(Lucide::FileUp),
            label: t("Transcribe a file…", "Datei transkribieren…").into(),
            keywords: "transcribe transkribieren audio video file datei import",
            detail: None,
            end: End::Keys("O"),
            run: Rc::new(|_, cx| super::history::pick_files(cx)),
        },
        Row {
            icon: Icon::new(IconName::FolderOpen),
            label: t("Open the notes folder", "Notizen-Ordner öffnen").into(),
            keywords: "notes notizen folder ordner explorer finder markdown",
            detail: None,
            end: End::None,
            run: Rc::new(|_, cx| super::open_notes_folder(cx)),
        },
    ]
}

fn places() -> Vec<Row> {
    let go = |route: Route| -> Run { Rc::new(move |_, cx| app::model(cx).update(cx, |m, cx| m.go(route.clone(), cx))) };
    vec![
        Row { icon: Icon::empty().path(crate::MARK_ICON), label: t("Conversations", "Gespräche").into(), keywords: "conversations gespräche history verlauf meetings calls", detail: None, end: End::Keys("1"), run: go(Route::History) },
        Row { icon: Icon::new(Lucide::MessageCircleQuestionMark), label: t("Ask", "Fragen").into(), keywords: "ask fragen question frage chat ai ki", detail: None, end: End::Keys("2"), run: go(Route::Ask) },
        Row { icon: Icon::new(Lucide::Zap), label: t("Auto-record", "Automatik").into(), keywords: "auto automatik automatic automatisch detect erkennen", detail: None, end: End::Keys("3"), run: go(Route::Auto) },
        Row {
            icon: Icon::new(IconName::Settings),
            label: t("Settings", "Einstellungen").into(),
            keywords: "settings einstellungen preferences optionen options",
            detail: None,
            end: End::Keys(","),
            run: Rc::new(|_, cx| app::model(cx).update(cx, |m, cx| m.open_settings_last(cx))),
        },
    ]
}

/// Settings rows the settings search finds for the same words; a pick opens the page and shows the row.
fn settings(query: &str) -> Vec<Row> {
    crate::shell::find_settings(query)
        .into_iter()
        .take(5)
        .map(|f| {
            let (target, title) = (f.target, f.title);
            Row {
                icon: target.icon(),
                label: title.into(),
                keywords: "",
                detail: None,
                end: End::Text(target.title().into()),
                run: Rc::new(move |_, cx| app::model(cx).update(cx, |m, cx| m.jump_to(target, title, cx))),
            }
        })
        .collect()
}
