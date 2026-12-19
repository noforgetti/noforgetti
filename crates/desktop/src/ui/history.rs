//! The history (App-UX "Verlauf"): calls by day, newest first, with search. Jobs that are still being
//! transcribed sit on top with their progress; a failed one says why and offers to try again.

use super::widgets::muted;
use crate::app::{self, JobState, JobView, Model, Route};
use crate::theme::Brand;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::label::Label;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::history::{self, Entry};
use noforgetti_core::i18n::{duration, t};

pub fn render(m: &Model, cx: &App) -> AnyElement {
    let query = m.query.trim();
    let hits = if query.is_empty() { None } else { Some(&m.hits) };
    let count = hits.map_or(m.entries.len(), |h| h.len());
    let header = h_flex()
        .w_full()
        .items_start()
        .justify_between()
        .child(
            v_flex()
                .gap_0p5()
                .child(Label::new(t("History", "Verlauf")).text_2xl().font_semibold())
                .child(muted(history::count_label(count, query), cx)),
        )
        .child(
            Button::new("transcribe-file")
                .outline()
                .icon(IconName::FileText)
                .label(t("Transcribe file…", "Datei transkribieren…"))
                .on_click(|_, _, cx| pick_files(cx)),
        );

    let today = noforgetti_core::note::local_now().date();
    // The keyboard's row, and the position of each row in the whole list ("3 von 6" for a screen reader).
    let selected = m.selected_note();
    let place = std::cell::Cell::new(0usize);
    let list = Place { selected: selected.as_deref(), total: count, next: &place };
    let mut body = v_flex().w_full().gap_5();
    if !m.jobs.is_empty() && hits.is_none() {
        body = body.child(super::widgets::group(None, false, m.jobs.iter().map(|j| job_row(j, cx)).collect(), cx));
    }
    match hits {
        Some(hits) if hits.is_empty() => {
            body = body.child(
                v_flex()
                    .gap_3()
                    .items_start()
                    .child(muted(format!("{} „{query}“", t("Nothing found for", "Nichts gefunden für")), cx))
                    .child(Button::new("clear-search").ghost().label(t("Clear search", "Suche löschen")).on_click(|_, _, cx| {
                        app::model(cx).update(cx, |m, cx| m.search(String::new(), cx))
                    })),
            )
        }
        Some(hits) => {
            let entries: Vec<(Entry, String)> = hits.iter().map(|h| (h.entry.clone(), h.excerpt.clone())).collect();
            body = body.child(super::widgets::group(None, false, entries.iter().map(|(e, ex)| entry_row(e, Some(ex), today, &list, cx)).collect(), cx));
        }
        None if m.entries.is_empty() && m.jobs.is_empty() => body = body.child(empty(cx)),
        None => {
            for (label, items) in history::groups(&m.entries, today, |e| e.start.date()) {
                body = body.child(super::widgets::group(Some(&label), false, items.iter().map(|e| entry_row(e, None, today, &list, cx)).collect(), cx));
            }
        }
    }
    v_flex().w_full().max_w(px(900.)).gap_5().px_8().py_6().child(header).child(body).into_any_element()
}

fn empty(cx: &App) -> impl IntoElement {
    v_flex()
        .gap_4()
        .py_10()
        .items_center()
        .child(Icon::new(IconName::Inbox).size_8().text_color(cx.theme().muted_foreground))
        .child(Label::new(t("Your conversations land here", "Hier landen deine Gespräche")).text_lg().font_semibold())
        .child(muted(
            t("As soon as your first conversation ends, the note is here. You can also drag an audio file into the window.",
              "Sobald dein erstes Gespräch endet, steht hier die Notiz. Du kannst auch eine Audiodatei ins Fenster ziehen."),
            cx,
        ))
        .child(
            h_flex()
                .gap_2()
                .child(Button::new("empty-record").primary().label(t("Start a test recording", "Probeaufnahme starten")).on_click(|_, _, cx| crate::recording::toggle(cx)))
                .child(Button::new("empty-file").outline().label(t("Transcribe file…", "Datei transkribieren…")).on_click(|_, _, cx| pick_files(cx))),
        )
}

fn job_row(job: &JobView, cx: &App) -> AnyElement {
    let id = job.id;
    let (status, fraction): (String, Option<f32>) = match &job.state {
        JobState::Waiting => (t("Waiting …", "Wartet …").into(), None),
        JobState::Model(text) => (format!("{} · {text}", t("Loading the speech model", "Sprachmodell wird geladen")), None),
        JobState::Transcribing(f) => (format!("{} {} %", t("Transcribing …", "Wird transkribiert …"), (f * 100.0).round() as u32), Some(*f)),
        JobState::Status(text) => (text.clone(), None),
        JobState::Failed(e) => (format!("{} {e}", t("Transcription failed:", "Transkription fehlgeschlagen:")), None),
    };
    let failed = matches!(job.state, JobState::Failed(_));
    h_flex()
        .w_full()
        .gap_3()
        .px_4()
        .py_3()
        .items_center()
        .child(app_badge(None, cx))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(Label::new(job.title.clone()).font_medium())
                .child(Label::new(status).text_sm().text_color(if failed { cx.theme().danger } else { cx.theme().muted_foreground }))
                .when_some(fraction, |el, f| el.child(Progress::new(("job-progress", id)).value(f * 100.0).h_1())),
        )
        .when(failed, |row| {
            // The audio is still there: try again, or let it go.
            row.child(
                h_flex()
                    .gap_1()
                    .child(Button::new(("job-retry", id)).small().outline().label(t("Try again", "Erneut versuchen")).on_click(move |_, _, cx| app::model(cx).update(cx, |m, cx| m.retry_job(id, cx))))
                    .child(Button::new(("job-discard", id)).small().ghost().label(t("Discard", "Verwerfen")).on_click(move |_, _, cx| app::model(cx).update(cx, |m, cx| m.cancel_job(id, cx)))),
            )
        })
        .when(!failed, |row| {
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

/// Where the rows of the list stand: which one the keyboard is on and how many there are.
struct Place<'a> {
    selected: Option<&'a std::path::Path>,
    total: usize,
    next: &'a std::cell::Cell<usize>,
}

fn entry_row(e: &Entry, excerpt: Option<&String>, today: time::Date, list: &Place, cx: &App) -> AnyElement {
    let path = e.path.clone();
    let position = list.next.get() + 1;
    list.next.set(position);
    let selected = list.selected == Some(e.path.as_path());
    let meta = [Some(when(e.start, today)), Some(duration(e.duration.as_seconds_f64())), e.app.clone()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    let text = excerpt.cloned().unwrap_or_else(|| e.excerpt.clone());
    div()
        .id(SharedString::from(format!("entry-{}", e.path.display())))
        .w_full()
        .cursor_pointer()
        .role(Role::ListBoxOption)
        .aria_label(e.title.clone())
        .aria_selected(selected)
        .aria_position_in_set(position)
        .aria_size_of_set(list.total)
        .hover(|s| s.bg(cx.theme().list_hover))
        // The keyboard's row: tinted, with a bar at the edge (visible without colour: App-UX "Fokus").
        .border_l_2()
        .border_color(if selected { Brand::accent(cx) } else { gpui_kit::transparent_black() })
        .when(selected, |el| el.bg(cx.theme().list_active))
        .when(selected, |el| el.anchor_scroll(Some(crate::shell::anchor_for(cx))))
        .on_click(move |_, _, cx| {
            let path = path.clone();
            app::model(cx).update(cx, |m, cx| m.open_note(path, Route::History, cx))
        })
        .child(
            h_flex()
                .w_full()
                .h(px(72.))
                .gap_3()
                .px_4()
                .items_center()
                .child(app_badge(e.app.as_deref(), cx))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            h_flex()
                                .gap_2()
                                .min_w_0()
                                .child(Label::new(e.title.clone()).font_medium().truncate())
                                .when(e.has_summary, |el| el.child(super::badge(t("Summary", "Kurzfassung"), cx)))
                                .when(e.recovered, |el| el.child(super::badge(t("Recovered", "Wiederhergestellt"), cx))),
                        )
                        .child(muted(meta, cx))
                        .when(!text.is_empty(), |el| el.child(Label::new(text).text_sm().truncate())),
                ),
        )
        .into_any_element()
}

/// "13:50" today and yesterday, the weekday this week, the date before.
fn when(start: time::PrimitiveDateTime, today: time::Date) -> String {
    let days = (today - start.date()).whole_days();
    if days <= 1 {
        format!("{:02}:{:02}", start.hour(), start.minute())
    } else if days < 7 {
        let names_de = ["Mo.", "Di.", "Mi.", "Do.", "Fr.", "Sa.", "So."];
        let names_en = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        let i = start.weekday().number_days_from_monday() as usize;
        t(names_en[i], names_de[i]).to_string()
    } else {
        format!("{:02}.{:02}.{}", start.day(), start.month() as u8, start.year())
    }
}

/// The app's short sign (T, Z, 3CX) or a file symbol for a transcribed file.
fn app_badge(app: Option<&str>, cx: &App) -> impl IntoElement {
    let badge = app.and_then(|name| noforgetti_core::detect::APPS.iter().find(|a| a.name == name || a.short == name).map(|a| a.badge));
    div()
        .size(px(36.))
        .flex_none()
        .rounded_md()
        .bg(cx.theme().muted)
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
