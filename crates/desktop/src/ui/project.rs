//! What a conversation belongs to (`noforgetti_core::project`): the row of projects above the list, which shows only those
//! of one, and the small dialog that gives a conversation its project. Nobody who does not use it sees more than a
//! quiet button in the note.

use super::widgets::{Field as _, muted};
use crate::app::{self, Model, Tone};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogButtonProps;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Selectable as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::history::Entry;
use noforgetti_core::i18n::{self, t};
use noforgetti_core::{detect, project};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// More than these stand behind "More", or the row would push the list down.
const SHOWN: usize = 6;

impl Model {
    /// The conversations of the list: all, or those of the chosen project.
    pub fn listed(&self) -> Vec<&Entry> {
        match &self.project {
            Some(name) => self.entries.iter().filter(|e| project::belongs(e, name)).collect(),
            None => self.entries.iter().collect(),
        }
    }

    /// Shows only the conversations of `name`, or all again.
    pub fn show_project(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        (self.project, self.rows, self.shell.selected) = (name, app::ROWS, None);
        if !self.query.trim().is_empty() {
            self.search(self.query.clone(), cx);
        }
        cx.notify();
    }

    /// Writes the project into these notes, beside the window: there may be hundreds of them, on a network drive.
    fn change_project(&mut self, notes: Vec<PathBuf>, name: Option<String>, cx: &mut Context<Self>) {
        let work = cx.background_executor().spawn(async move { project::change(&notes, name.as_deref()) });
        cx.spawn(async move |this, cx| {
            let failed = work.await;
            let _ = this.update(cx, |m, cx| {
                if failed > 0 {
                    m.say(Tone::Error, format!("{} {}", i18n::count(failed as u64, "note", "notes", "Notiz", "Notizen"), t("could not be changed.", "ließen sich nicht ändern.")));
                }
                m.refresh_history(cx);
            });
        })
        .detach();
    }

    /// A new conversation joins the project of the last one with the same title.
    pub fn join_project(&mut self, note: PathBuf, cx: &mut Context<Self>) {
        let found = self.look(cx, move |history| {
            let names: Vec<&str> = detect::APPS.iter().map(|app| app.name).collect();
            project::guess(&history.entries(), &note, &names).map(|name| (note, name))
        });
        cx.spawn(async move |this, cx| {
            if let Some((note, name)) = found.await {
                let _ = this.update(cx, |m, cx| m.change_project(vec![note], Some(name), cx));
            }
        })
        .detach();
    }
}

/// "All · Lindner 4 · Behrend 3", the one used last first. Nothing while no conversation has a project.
pub fn filter_row(m: &Model, cx: &App) -> Option<AnyElement> {
    let all = project::all(&m.entries);
    if all.is_empty() {
        return None;
    }
    let chosen = |name: &str| m.project.as_ref().is_some_and(|p| p.to_lowercase() == name.to_lowercase());
    // The chosen one is always in sight.
    let shown = |i: usize, name: &str| i < SHOWN || chosen(name);
    let show = |name: Option<String>| move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
        let name = name.clone();
        app::model(cx).update(cx, |m, cx| m.show_project(name, cx))
    };
    let mut row = h_flex().id("projects").w_full().flex_wrap().gap(px(6.)).px(px(6.)).child(
        Button::new("project-all").small().ghost().rounded_full().selected(m.project.is_none()).label(t("All", "Alle")).on_click(show(None)),
    );
    for (i, (name, count)) in all.iter().enumerate().filter(|(i, (name, _))| shown(*i, name)) {
        let (rename, of) = (name.clone(), *count);
        // A second click shows all again.
        let next = (!chosen(name)).then(|| name.clone());
        row = row.child(
            div()
                .id(("project-place", i))
                .child(
                    Button::new(("project", i))
                        .small()
                        .ghost()
                        .rounded_full()
                        .selected(chosen(name))
                        .child(h_flex().gap(px(6.)).child(div().max_w(px(220.)).truncate().child(name.clone())).child(muted(count.to_string(), cx).text_xs()))
                        .accessibility_label(format!("{name}, {}", i18n::count(*count as u64, "conversation", "conversations", "Gespräch", "Gespräche")))
                        .on_click(show(next)),
                )
                .context_menu(move |menu, _, _| {
                    let name = rename.clone();
                    menu.item(super::widgets::entry(Lucide::Pencil, t("Rename…", "Umbenennen…")).on_click(move |_, window, cx| rename_dialog(name.clone(), of, window, cx)))
                }),
        );
    }
    let rest: Vec<(String, usize)> = all.iter().enumerate().filter(|(i, (name, _))| !shown(*i, name)).map(|(_, p)| p.clone()).collect();
    if !rest.is_empty() {
        row = row.child(Button::new("project-more").small().ghost().rounded_full().label(t("More", "Mehr")).dropdown_caret(true).dropdown_menu(move |menu, _, _| {
            rest.iter().fold(menu.scrollable(true), |menu, (name, count)| menu.item(PopupMenuItem::new(format!("{name} · {count}")).on_click(show(Some(name.clone())))))
        }));
    }
    Some(row.into_any_element())
}

/// The button beside the date of a note: its project, or the way to give it one.
pub fn note_button(note: &Path, title: &str, current: Option<String>) -> Button {
    let (note, title, label) = (note.to_path_buf(), title.to_string(), current.clone().unwrap_or_else(|| t("Project", "Projekt").to_string()));
    Button::new("note-project")
        .ghost()
        .xsmall()
        .icon(if current.is_some() { Lucide::Folder } else { Lucide::FolderPlus })
        .label(label.clone())
        .accessibility_label(if current.is_some() { format!("{}: {label}", t("Project", "Projekt")) } else { t("Add to a project", "Einem Projekt zuordnen").to_string() })
        .tooltip(t("Client, project or topic", "Kunde, Projekt oder Thema"))
        .on_click(move |_, window, cx| choose_dialog(note.clone(), title.clone(), current.clone(), window, cx))
}

/// Asks for the project of one conversation: type a name, or click one that is there.
pub fn choose_dialog(note: PathBuf, title: String, current: Option<String>, window: &mut Window, cx: &mut App) {
    let known = project::all(&app::model(cx).read(cx).entries);
    let names: Vec<&str> = detect::APPS.iter().map(|app| app.name).collect();
    let follows = !noforgetti_core::summary::is_generic_title(&title, &names);
    let has_one = current.is_some();
    let apply = {
        let known = known.clone();
        move |typed: &str, cx: &mut App| {
            // An empty field takes it away.
            let name = project::spelled(typed, &known);
            app::model(cx).update(cx, |m, cx| m.change_project(vec![note.clone()], name, cx));
            true
        }
    };
    let hint = match (has_one, follows) {
        (true, _) => t("Empty the field to take the conversation out of its project.", "Leer das Feld, um das Gespräch aus dem Projekt zu nehmen.").to_string(),
        (false, true) => t("Later conversations called “{}” join it by themselves.", "Spätere Gespräche mit dem Titel „{}“ kommen von selbst dazu.").replace("{}", &title),
        (false, false) => t("A client, a project or a topic.", "Ein Kunde, ein Projekt oder ein Thema.").to_string(),
    };
    let offers = known.into_iter().map(|(name, _)| name).filter(|name| Some(name) != current.as_ref()).take(12).collect();
    name_dialog(t("Which project does it belong to?", "Zu welchem Projekt gehört es?"), current.unwrap_or_default(), hint, offers, t("Apply", "Übernehmen"), apply, window, cx);
}

/// Another name for a project, in all its notes. A name that is there already joins the two.
fn rename_dialog(name: String, count: usize, window: &mut Window, cx: &mut App) {
    let hint = t("It changes in {}. A name that exists already joins both.", "Geändert wird es in {}. Gibt es den Namen schon, werden beide eins.").replace("{}", &i18n::count(count as u64, "conversation", "conversations", "Gespräch", "Gesprächen"));
    let old = name.clone();
    let apply = move |typed: &str, cx: &mut App| {
        app::model(cx).update(cx, |m, cx| {
            let known: Vec<(String, usize)> = project::all(&m.entries).into_iter().filter(|(k, _)| *k != old).collect();
            let Some(new) = project::spelled(typed, &known) else { return false };
            let notes = m.entries.iter().filter(|e| project::belongs(e, &old)).map(|e| e.path.clone()).collect();
            if m.project.is_some() {
                m.project = Some(new.clone());
            }
            m.change_project(notes, Some(new), cx);
            true
        })
    };
    name_dialog(t("Rename the project", "Projekt umbenennen"), name, hint, Vec::new(), t("Rename", "Umbenennen"), apply, window, cx);
}

/// One field, names to click below it, and a sentence on what happens. `apply` says whether the dialog may close.
#[allow(clippy::too_many_arguments)]
fn name_dialog(title: &'static str, prefill: String, hint: String, offers: Vec<String>, ok: &'static str, apply: impl Fn(&str, &mut App) -> bool + 'static, window: &mut Window, cx: &mut App) {
    let input = cx.new(|cx| InputState::new(window, cx).placeholder(t("For example Lindner", "Zum Beispiel Lindner")));
    input.update(cx, |field, cx| {
        field.set_value(prefill, window, cx);
        field.select_all(window, cx);
    });
    let apply = Rc::new(apply);
    // Enter in the field does what the button does.
    {
        let apply = apply.clone();
        window
            .subscribe(&input, cx, move |input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) && apply(&input.read(cx).value(), cx) {
                    window.close_dialog(cx);
                }
            })
            .detach();
    }
    let focus_once = Cell::new(true);
    window.open_alert_dialog(cx, move |dialog, window, cx| {
        if focus_once.replace(false) {
            input.focus_handle(cx).focus(window, cx);
        }
        let mut body = v_flex().gap_3().w_full().child(Input::new(&input).field(cx).aria_label(t("Project", "Projekt")));
        if !offers.is_empty() {
            body = body.child(h_flex().flex_wrap().gap_2().children(offers.iter().enumerate().map(|(i, name)| {
                let (input, name) = (input.clone(), name.clone());
                Button::new(("project-offer", i)).small().outline().rounded_full().label(name.clone()).on_click(move |_, window, cx| input.update(cx, |field, cx| field.set_value(name.clone(), window, cx)))
            })));
        }
        let (input, apply) = (input.clone(), apply.clone());
        dialog
            .title(title)
            .child(body.child(muted(hint.clone(), cx)))
            .show_cancel(true)
            .button_props(DialogButtonProps::default().ok_text(ok).cancel_text(t("Cancel", "Abbrechen")).on_ok(move |_, _, cx| {
                let typed = input.read(cx).value().to_string();
                apply(&typed, cx)
            }))
    });
}
