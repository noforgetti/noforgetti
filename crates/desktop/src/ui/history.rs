//! The conversations: calls by day, newest first, with the search as a large field
//! on top. Jobs that are still being transcribed sit on top with their progress; a failed one says why and offers to
//! try again. One calm column in the middle of the window, rows without boxes, the time on the right.

use super::widgets::Field as _;
use super::widgets::{entry, entry_danger, muted};
use crate::app::{self, JobState, JobView, Model, Route};
use crate::theme::{Brand, scaled};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::label::Label;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::history::{self, Entry, Hit};
use noforgetti_core::i18n::{duration, t};

pub fn render(m: &Model, search: &Entity<InputState>, cx: &App) -> AnyElement {
    let query = m.query.trim();
    let hits = m.hits.as_ref();
    let listed = m.listed();
    let count = hits.map_or(listed.len(), |h| h.len());
    // Nothing yet: no count, no search and no second "Transcribe a file" beside the one the empty page offers.
    let nothing_yet = query.is_empty() && m.entries.is_empty() && m.jobs.is_empty() && m.history_read;
    // One line on top: the page's name with its icon, how many there are, and the way to bring in a file.
    let header = h_flex()
        .w_full()
        .gap(px(10.))
        .items_center()
        .child(Label::new(t("Conversations", "Gespräche")).text_size(scaled(24.)).line_height(scaled(32.)).font_semibold())
        // Beside the title the bare number; during a search what it found ("3 Treffer für „Angebot“").
        .when(!nothing_yet, |el| el.child(muted(match hits {
            _ if !m.history_read => t("Reading them …", "Werden gelesen …").to_string(),
            _ if query.is_empty() => count.to_string(),
            None => t("Searching …", "Wird gesucht …").to_string(),
            Some(_) => history::count_label(count, &m.hits_for),
        }, cx).text_size(scaled(13.)).pt(px(4.)).truncate().min_w_0()))
        .child(div().flex_1())
        .when(!nothing_yet, |el| el.child(
            Button::new("transcribe-file")
                .outline()
                .small()
                .flex_none()
                .icon(Icon::new(Lucide::FileUp).small())
                .label(t("Transcribe a file…", "Datei transkribieren…"))
                .tooltip(t("Audio or video from your computer", "Audio oder Video von deinem Rechner"))
                .on_click(|_, _, cx| pick_files(cx)),
        ));
    // The search: a large field, only for searching.
    let dark = cx.theme().mode.is_dark();
    let field = h_flex()
        .w_full()
        .h(scaled(48.))
        .pl(px(18.))
        .pr(px(10.))
        .gap_2()
        .items_center()
        .rounded_full()
        .border_1()
        .border_color(cx.theme().border)
        .bg(if dark { rgb(0x2F2F2F) } else { rgb(0xFFFFFF) })
        .child(Icon::new(IconName::Search).small().text_color(cx.theme().muted_foreground))
        .child(
            // The arrow keys and Enter reach the list from here too, but nothing that changes a conversation.
            div().flex_1().min_w_0().key_context(crate::shell::SEARCH).child(
                Input::new(search).field(cx)
                    .appearance(false)
                    .cleanable(true)
                    .accessibility_id("search")
                    .aria_label(t("Search conversations", "Gespräche durchsuchen")),
            ),
        );

    let today = noforgetti_core::note::local_now().date();
    // The keyboard's row, and the position of each row in the whole list ("3 von 6" for a screen reader).
    let selected = m.selected_note();
    let place = std::cell::Cell::new(0usize);
    let list = Place { selected: selected.as_deref(), total: count, next: &place, one_project: m.project.is_some() };
    let mut body = v_flex().w_full().gap(px(28.));
    if let Some(problem) = crate::recording::read(cx, |c| c.problem.clone()) {
        let read = Button::new("problem-read").outline().small().label(t("OK", "OK")).on_click(|_, _, cx| crate::recording::problem_read(cx));
        body = body.child(super::widgets::notice_card(problem, read, cx));
    }
    if hits.is_none() && m.project.is_none() && let Some(next) = m.next_appointment() {
        let people = next.people.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
        body = body.child(section(
            Some(t("Next conversation", "Nächstes Gespräch")),
            vec![
                h_flex()
                    .id("next-conversation")
                    .w_full()
                    .gap(px(12.))
                    .px(px(12.))
                    .py(px(10.))
                    .items_center()
                    .child(Icon::new(Lucide::CalendarDays).small().text_color(cx.theme().muted_foreground))
                    .child(Label::new(next.title.clone()).text_sm().font_medium().truncate())
                    .child(muted(people, cx).text_size(scaled(13.)).flex_1().min_w_0().truncate())
                    .child(muted(crate::calendar::when(next.start), cx).flex_none())
                    .into_any_element(),
            ],
            cx,
        ));
    }
    if !m.jobs.is_empty() && hits.is_none() {
        body = body.child(section(Some(t("Being processed", "Wird verarbeitet")), m.jobs.iter().map(|j| job_row(j, cx)).collect(), cx));
    }
    match hits {
        Some(hits) if hits.is_empty() => {
            body = body.child(
                v_flex()
                    .w_full()
                    .gap_3()
                    .py(px(24.))
                    .items_center()
                    .child(muted(format!("{} „{}“", t("Nothing found for", "Nichts gefunden für"), m.hits_for), cx))
                    .child(Button::new("clear-search").ghost().label(t("Clear search", "Suche löschen")).on_click({
                        // The field as well, and the list follows it.
                        let search = search.clone();
                        move |_, window, cx| {
                            search.update(cx, |field, cx| field.set_value("", window, cx));
                            app::model(cx).update(cx, |m, cx| m.search(String::new(), cx))
                        }
                    })),
            )
        }
        Some(hits) => {
            let found = hits.iter().take(m.rows).map(|h| entry_row(&h.entry, Some(h), today, &list, cx)).collect();
            body = body.child(rows(vec![section(None, found, cx).into_any_element()], m));
        }
        // A folder the user chose that is gone (a network drive away, a USB stick out) says so instead of looking empty.
        None if m.entries.is_empty() && m.jobs.is_empty() && !m.config.general.notes_folder.trim().is_empty() && !m.config.notes_dir().is_dir() => {
            body = body.child(unreachable(&m.config.notes_dir(), cx))
        }
        None if nothing_yet => body = body.child(empty(cx)),
        None => {
            let days = history::groups(&listed[..m.rows.min(count)], today, |e| e.start.date())
                .into_iter()
                .map(|(label, items)| section(Some(&label), items.iter().map(|e| entry_row(e, None, today, &list, cx)).collect(), cx).into_any_element())
                .collect();
            body = body.child(rows(days, m));
        }
    }
    v_flex()
        .w_full()
        .max_w(px(LIST_WIDTH))
        .mx_auto()
        .gap(px(20.))
        .px(px(32.))
        .pt(px(28.))
        .pb(px(48.))
        .child(header)
        .when(!nothing_yet, |el| el.child(v_flex().w_full().gap(px(12.)).child(field).children(super::project::filter_row(m, cx))))
        .child(body)
        .into_any_element()
}

/// The conversations as a list with options: one Tab stop, the arrow keys move inside it. Only the rows, so that Enter on a
/// button beside them presses the button.
fn rows(days: Vec<AnyElement>, m: &Model) -> impl IntoElement {
    v_flex()
        .id("history-list")
        .w_full()
        .gap(px(28.))
        .key_context(crate::shell::LIST)
        .when_some(m.shell.list_focus.as_ref(), |el, focus| el.track_focus(focus))
        .role(Role::ListBox)
        .aria_label(t("Conversations", "Gespräche"))
        .children(days)
        .when(m.rows < m.hits.as_ref().map_or_else(|| m.listed().len(), Vec::len), |el| el.child(more()))
}

/// The end of the rows drawn so far: once it comes near while scrolling, the next ones are drawn too.
fn more() -> impl IntoElement {
    canvas(
        |end, window, _| {
            if end.top() < window.viewport_size().height * 2. {
                window.on_next_frame(|_, cx| {
                    app::model(cx).update(cx, |m, cx| {
                        m.rows += app::ROWS;
                        cx.notify();
                    })
                });
            }
        },
        |_, _, _, _| {},
    )
    .h(px(1.))
}

/// The column of the conversations; a little wider than the settings.
const LIST_WIDTH: f32 = 784.;

/// A day's rows under a small heading, without a box around them. Each has its own id: labels are named by the line that
/// builds them, and with one name for all headings a screen reader would read only the first.
fn section(title: Option<&str>, rows: Vec<AnyElement>, cx: &App) -> impl IntoElement {
    v_flex()
        .id(SharedString::from(format!("section-{}", title.unwrap_or_default())))
        .w_full()
        .gap(px(6.))
        .when_some(title, |el, title| el.child(div().px(px(12.)).child(Label::new(title.to_string()).text_xs().font_medium().text_color(cx.theme().muted_foreground))))
        .child(v_flex().w_full().gap(px(2.)).children(rows))
}

fn empty(cx: &App) -> impl IntoElement {
    v_flex()
        .gap(px(12.))
        .py(px(32.))
        .items_center()
        .child(Label::new(t("Your conversations land here", "Hier landen deine Gespräche")).text_size(scaled(18.)).line_height(scaled(26.)).font_semibold())
        .child(div().max_w(px(420.)).text_center().child(muted(
            t("As soon as your first conversation ends, the note is here. You can also drag an audio file into the window.",
              "Sobald dein erstes Gespräch endet, steht hier die Notiz. Du kannst auch eine Audiodatei ins Fenster ziehen."),
            cx,
        ).line_height(scaled(22.))))
        .child(
            h_flex()
                .pt(px(8.))
                .gap_2()
                .child(if crate::recording::read(cx, |c| c.active.is_some()) {
                    Button::new("empty-live").primary().label(t("Show the recording", "Zur Aufnahme")).on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.go(Route::Live, cx)))
                } else {
                    Button::new("empty-record").primary().label(t("Record now", "Jetzt aufnehmen")).on_click(|_, _, cx| crate::recording::toggle_from_window(cx))
                })
                .child(Button::new("empty-file").outline().label(t("Transcribe a file…", "Datei transkribieren…")).on_click(|_, _, cx| pick_files(cx))),
        )
}

fn unreachable(folder: &std::path::Path, cx: &App) -> impl IntoElement {
    v_flex()
        .gap(px(12.))
        .py(px(32.))
        .items_center()
        .child(Label::new(t("The notes folder cannot be reached", "Der Notizen-Ordner ist nicht erreichbar")).text_size(scaled(18.)).line_height(scaled(26.)).font_semibold())
        .child(div().max_w(px(460.)).text_center().child(muted(
            format!(
                "{}\n{}",
                folder.display(),
                t(
                    "Is the network drive connected or the USB stick plugged in? New conversations wait until it is back.",
                    "Ist das Netzlaufwerk verbunden oder der USB-Stick eingesteckt? Neue Gespräche warten, bis er wieder da ist."
                )
            ),
            cx,
        ).line_height(scaled(22.))))
        .child(
            h_flex().pt(px(8.)).child(
                Button::new("unreachable-pick").outline().label(t("Choose another folder…", "Anderen Ordner wählen…")).on_click(|_, window, cx| super::pick_notes_folder(window, cx)),
            ),
        )
}

fn job_row(job: &JobView, cx: &App) -> AnyElement {
    let id = job.id;
    let (status, fraction) = job.progress();
    let failed = matches!(job.state, JobState::Failed(_));
    let working = !job.state.over() && job.state != JobState::Waiting;
    h_flex()
        .id(("job", id))
        .w_full()
        .min_h(scaled(64.))
        .gap(px(12.))
        .px(px(12.))
        .py(px(10.))
        .rounded(px(10.))
        .bg(cx.theme().list_hover)
        .items_center()
        .child(app_badge(None, cx))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(4.))
                .child(Label::new(job.title.clone()).text_sm().font_semibold())
                .child(
                    h_flex()
                        .gap(px(6.))
                        .items_center()
                        .when(working, |el| el.child(super::widgets::busy(cx)))
                        .child(Label::new(status).text_size(scaled(13.)).min_w_0().text_color(if failed { cx.theme().danger } else { cx.theme().muted_foreground })),
                )
                .when_some(fraction, |el, f| el.child(Progress::new(("job-progress", id)).value(f * 100.0).h_1())),
        )
        .when(job.state.over(), |row| {
            // The audio is still there: try again, or let it go.
            row.child(
                h_flex()
                    .gap_1()
                    .child(Button::new(("job-retry", id)).small().outline().label(t("Try again", "Erneut versuchen")).on_click(move |_, _, cx| app::model(cx).update(cx, |m, cx| m.retry_job(id, cx))))
                    .child(Button::new(("job-discard", id)).small().ghost().label(t("Discard", "Verwerfen")).on_click(move |_, window, cx| discard_job(id, window, cx))),
            )
        })
        .when(!job.state.over() && job.state != JobState::Cancelling, |row| {
            row.child(
                Button::new(("job-cancel", id))
                    .ghost()
                    .small()
                    .icon(IconName::Close)
                    .accessibility_label(t("Cancel", "Abbrechen"))
                    .on_click(move |_, _, cx| app::model(cx).update(cx, |m, cx| m.cancel_job(id, cx))),
            )
        })
        .into_any_element()
}

/// "Verwerfen" on a line that is over. It stands beside "Erneut versuchen", and a recording has no note yet.
fn discard_job(id: noforgetti_core::pipeline::JobId, window: &mut Window, cx: &mut App) {
    let discard = move |cx: &mut App| app::model(cx).update(cx, |m, cx| m.discard_job(id, cx));
    if !app::model(cx).read(cx).pipeline.holds_recording(id) {
        return discard(cx);
    }
    let text = super::in_bin("It has no note yet. The recording goes to the {}.", "Sie hat noch keine Notiz. Die Aufnahme kommt in den Papierkorb.");
    super::settings::confirm(window, cx, t("Discard this recording?", "Diese Aufnahme verwerfen?").into(), text.into(), t("Discard", "Verwerfen"), true, move |_, cx| discard(cx));
}

/// Where the rows of the list stand: which one the keyboard is on and how many there are.
struct Place<'a> {
    selected: Option<&'a std::path::Path>,
    total: usize,
    next: &'a std::cell::Cell<usize>,
    /// All of them belong to the chosen project, which stands above the list.
    one_project: bool,
}

fn entry_row(e: &Entry, hit: Option<&Hit>, today: time::Date, list: &Place, cx: &App) -> AnyElement {
    let (path, menu_path, has_summary) = (e.path.clone(), e.path.clone(), e.has_summary);
    let position = list.next.get() + 1;
    list.next.set(position);
    let selected = list.selected == Some(e.path.as_path());
    let summary = e.has_summary.then(|| t("with summary", "mit Zusammenfassung").to_string());
    let meta = [e.app.clone(), Some(duration(e.duration.as_seconds_f64())), e.project.clone().filter(|_| !list.one_project), summary].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    // What was searched for stands out where it was found.
    let marked = |text: &str, marks: &[std::ops::Range<usize>]| {
        let style = HighlightStyle { color: Some(Brand::accent(cx).into()), font_weight: Some(FontWeight::SEMIBOLD), ..Default::default() };
        StyledText::new(text.to_string()).with_highlights(marks.iter().map(|m| (m.clone(), style)).collect::<Vec<_>>())
    };
    // The text only under a search hit: the passage that matched, on up to two lines.
    let text = hit.filter(|h| !h.excerpt.is_empty()).map(|h| marked(&h.excerpt, &h.excerpt_marks));
    let title = marked(&e.title, hit.map_or(&[][..], |h| &h.title_marks));
    div()
        .id(SharedString::from(format!("entry-{}", e.path.display())))
        .w_full()
        .cursor_pointer()
        .role(Role::ListBoxOption)
        // The title alone is often the same ("Weekly"): when it was and how long it took tell the rows apart.
        .aria_label([e.title.clone(), when(e.start, today), meta.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "))
        .aria_selected(selected)
        .when(selected, |el| el.aria_active_descendant())
        .aria_position_in_set(position)
        .aria_size_of_set(list.total)
        .rounded(px(10.))
        .hover(|s| s.bg(cx.theme().list_hover))
        // The keyboard's row: tinted and framed (visible without colour).
        .border_1()
        .border_color(if selected { cx.theme().ring } else { gpui_kit::transparent_black() })
        .when(selected, |el| el.bg(cx.theme().list_active))
        .when(selected, |el| el.anchor_scroll(Some(crate::shell::anchor_for(cx))))
        .on_click(move |_, _, cx| {
            let path = path.clone();
            app::model(cx).update(cx, |m, cx| m.open_note(path, Route::History, cx))
        })
        .child(
            h_flex()
                .w_full()
                .min_h(scaled(60.))
                .gap(px(12.))
                .px(px(12.))
                .py(px(10.))
                .items_center()
                .child(app_badge(e.app.as_deref(), cx))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(
                            h_flex()
                                .gap_2()
                                .min_w_0()
                                .items_center()
                                .child(div().text_sm().line_height(scaled(20.)).font_semibold().truncate().child(title))
                                .when(e.recovered, |el| el.child(super::badge(t("Recovered", "Wiederhergestellt"), cx))),
                        )
                        .child(muted(meta, cx).text_size(scaled(13.)).line_height(scaled(18.)))
                        .when_some(text, |el, text| el.child(div().pt(px(2.)).text_size(scaled(13.)).line_height(scaled(20.)).line_clamp(2).text_ellipsis().child(text))),
                )
                .child(Label::new(if hit.is_some() { when(e.start, today) } else { under_its_day(e.start, today) }).text_xs().text_color(cx.theme().muted_foreground).flex_none().self_start().pt(px(2.))),
        )
        .context_menu(move |menu, _, cx| row_menu(menu, &menu_path, has_summary, cx))
        .into_any_element()
}

/// The right-click menu of a row: what one does with a conversation without opening it.
fn row_menu(menu: PopupMenu, path: &std::path::Path, summary: bool, cx: &mut App) -> PopupMenu {
    app::model(cx).update(cx, |m, cx| {
        // The frame shows which row the menu is for.
        m.shell.selected = Some(path.to_path_buf());
        cx.notify();
    });
    let to = |act: fn(&std::path::Path, &mut Window, &mut App)| {
        let path = path.to_path_buf();
        move |_: &ClickEvent, window: &mut Window, cx: &mut App| act(&path, window, cx)
    };
    let menu = menu.min_w(px(240.)).item(entry(IconName::FileText, t("Open", "Öffnen")).on_click(to(|path, _, cx| {
        app::model(cx).update(cx, |m, cx| m.open_note(path.to_path_buf(), Route::History, cx))
    })));
    let menu = if summary {
        menu.item(entry(IconName::Copy, t("Copy summary", "Zusammenfassung kopieren")).on_click(to(|path, _, cx| {
            match noforgetti_core::note::read(path).map(|text| noforgetti_core::note::summary_text(&text)) {
                Ok(Some(text)) => crate::clipboard::copy_formatted(&noforgetti_core::summary::evidence::without_times(&text), cx),
                Ok(None) => {}
                Err(e) => app::model(cx).update(cx, |m, _| m.say(app::Tone::Error, e.to_string())),
            }
        })))
    } else {
        menu
    };
    menu.item(entry(Lucide::Pencil, t("Rename", "Umbenennen")).on_click(to(|path, _, cx| app::model(cx).update(cx, |m, cx| m.rename_note(path.to_path_buf(), cx)))))
        .item(entry(Lucide::Folder, t("Project…", "Projekt…")).on_click(to(|path, window, cx| {
            let found = app::model(cx).read(cx).entries.iter().find(|e| e.path == path).map(|e| (e.title.clone(), e.project.clone()));
            if let Some((title, project)) = found {
                super::project::choose_dialog(path.to_path_buf(), title, project, window, cx);
            }
        })))
        .item(PopupMenuItem::separator())
        .item(entry(IconName::ExternalLink, t("Open in another app", "In anderem Programm öffnen")).on_click(to(|path, _, cx| cx.open_with_system(path))))
        .item(entry(IconName::FolderOpen, super::show_in_folder_label()).on_click(to(|path, _, cx| super::note::show_in_folder(path, cx))))
        .item(PopupMenuItem::separator())
        .item(entry_danger(Lucide::Trash, t("Delete", "Löschen")).on_click(to(confirm_delete)))
}

/// Del in the list, or its right-click menu: the same question as in the open note.
pub(super) fn confirm_delete(path: &std::path::Path, window: &mut Window, cx: &mut App) {
    let recordings = noforgetti_core::paths::recordings_dir();
    let Some(entry) = history::entry(path, &recordings) else { return };
    let with_audio = history::deletes_audio(&entry, &app::model(cx).read(cx).entries, &recordings);
    let text = if with_audio {
        super::in_bin("The note and its audio go to the {}. You can restore them from there.", "Die Notiz und ihr Audio kommen in den Papierkorb. Dort kannst du sie wiederherstellen.")
    } else if entry.app.is_some() {
        super::in_bin("The note goes to the {}. You can restore it from there.", "Die Notiz kommt in den Papierkorb. Dort kannst du sie wiederherstellen.")
    } else {
        super::in_bin("The note goes to the {}. Your original file stays where it is.", "Die Notiz kommt in den Papierkorb. Deine ursprüngliche Datei bleibt, wo sie ist.")
    };
    super::settings::confirm(window, cx, super::delete_question(&entry.title).into(), text.into(), t("Delete", "Löschen"), true, move |_, cx| {
        let entry = entry.clone();
        app::model(cx).update(cx, |m, cx| match history::delete(&entry, &m.entries, &noforgetti_core::paths::recordings_dir()) {
            Ok(()) => {
                let _ = noforgetti_core::speakers::VoiceLibrary::update(|lib| lib.forget_note(&entry.path));
                m.shell.selected = None;
                m.note_deleted(&entry.path, cx);
                m.refresh_history(cx);
                m.say(app::Tone::Success, super::in_bin("Moved to the {}", "In den Papierkorb gelegt"));
            }
            Err(e) => m.say(app::Tone::Error, format!("{e:#}")),
        });
    });
}

/// As `when`, in the list, where the day stands above the rows of yesterday.
fn under_its_day(start: time::PrimitiveDateTime, today: time::Date) -> String {
    if (today - start.date()).whole_days() == 1 { format!("{:02}:{:02}", start.hour(), start.minute()) } else { when(start, today) }
}

/// "13:50" today, "Gestern 13:50", the weekday this week, the date before.
pub(super) fn when(start: time::PrimitiveDateTime, today: time::Date) -> String {
    let days = (today - start.date()).whole_days();
    if days <= 1 {
        let clock = format!("{:02}:{:02}", start.hour(), start.minute());
        if days == 1 { format!("{} {clock}", t("Yesterday", "Gestern")) } else { clock }
    } else if days < 7 {
        let names_de = ["Mo.", "Di.", "Mi.", "Do.", "Fr.", "Sa.", "So."];
        let names_en = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        let i = start.weekday().number_days_from_monday() as usize;
        t(names_en[i], names_de[i]).to_string()
    } else {
        crate::tray::day(start.date(), true)
    }
}

/// The app's short sign (T, Z, 3CX) or a file symbol for a transcribed file.
fn app_badge(app: Option<&str>, cx: &App) -> impl IntoElement {
    // "Teams (browser)" is Teams.
    let app = app.map(|name| name.split(" (").next().unwrap_or(name));
    let badge = app.and_then(|name| noforgetti_core::detect::APPS.iter().find(|a| a.name == name || a.short == name).map(|a| a.badge));
    div()
        .size(px(36.))
        .flex_none()
        .rounded(px(10.))
        // See-through, so it also stands out on the highlighted row.
        .bg(cx.theme().foreground.opacity(0.07))
        .flex()
        .items_center()
        .justify_center()
        .child(match badge {
            Some(b) => Label::new(b).text_xs().font_semibold().text_color(Brand::accent(cx)).into_any_element(),
            None => Icon::new(IconName::FileText).small().text_color(cx.theme().muted_foreground).into_any_element(),
        })
}

pub fn pick_files(cx: &mut App) {
    let rx = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: true,
        prompt: Some(t("Transcribe", "Transkribieren").into()),
    });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = rx.await {
            cx.update(|cx| app::model(cx).update(cx, |m, cx| m.transcribe_files(paths, cx)));
        }
    })
    .detach();
}
