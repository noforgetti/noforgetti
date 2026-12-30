//! The Transcription page: language, the model list with download, delete and the
//! "selected" radio, speaker separation, the word list and what the models take on the disk.

use super::widgets::Field as _;
use super::settings::{confirm, opener, select, switch, switch_row};
use super::settings_state::ui;
use super::widgets::{group, muted, page, row, row_i, wide_row};
use crate::app::{self, Model};
use crate::theme::Brand;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::label::Label;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::radio::Radio;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::i18n::{self, t};
use noforgetti_core::models::{self, Languages, SpeechModel};
use noforgetti_core::speakers::VoiceLibrary;
use noforgetti_core::summary::local;

/// Language codes with their names; the list for a model is the part of this it knows.
const LANGUAGES: &[(&str, &str, &str)] = &[
    ("de", "German", "Deutsch"),
    ("en", "English", "Englisch"),
    ("fr", "French", "Französisch"),
    ("es", "Spanish", "Spanisch"),
    ("it", "Italian", "Italienisch"),
    ("nl", "Dutch", "Niederländisch"),
    ("pt", "Portuguese", "Portugiesisch"),
    ("pl", "Polish", "Polnisch"),
    ("cs", "Czech", "Tschechisch"),
    ("sk", "Slovak", "Slowakisch"),
    ("sl", "Slovenian", "Slowenisch"),
    ("hu", "Hungarian", "Ungarisch"),
    ("ro", "Romanian", "Rumänisch"),
    ("bg", "Bulgarian", "Bulgarisch"),
    ("hr", "Croatian", "Kroatisch"),
    ("el", "Greek", "Griechisch"),
    ("da", "Danish", "Dänisch"),
    ("sv", "Swedish", "Schwedisch"),
    ("fi", "Finnish", "Finnisch"),
    ("et", "Estonian", "Estnisch"),
    ("lv", "Latvian", "Lettisch"),
    ("lt", "Lithuanian", "Litauisch"),
    ("mt", "Maltese", "Maltesisch"),
    ("uk", "Ukrainian", "Ukrainisch"),
    ("ru", "Russian", "Russisch"),
    ("tr", "Turkish", "Türkisch"),
    ("ar", "Arabic", "Arabisch"),
    ("hi", "Hindi", "Hindi"),
    ("zh", "Chinese", "Chinesisch"),
    ("ja", "Japanese", "Japanisch"),
    ("ko", "Korean", "Koreanisch"),
    ("vi", "Vietnamese", "Vietnamesisch"),
];

fn language_name(code: &str) -> String {
    match LANGUAGES.iter().find(|(c, ..)| *c == code) {
        Some((_, en, de)) => t(en, de).to_string(),
        None if code == "auto" => t("Automatic", "Automatisch").to_string(),
        None => code.to_string(),
    }
}

/// Which languages a model lets one choose between.
fn languages_of(model: &SpeechModel) -> Vec<&'static str> {
    if model.languages.is_empty() {
        LANGUAGES.iter().map(|(c, ..)| *c).collect()
    } else {
        model.languages.to_vec()
    }
}

/// "25 languages", or the names when there are only a few.
fn languages_text(model: &SpeechModel) -> String {
    match model.languages.len() {
        0 if model.id == "omnilingual" => t("more than 1,600 languages", "über 1.600 Sprachen").to_string(),
        0 => t("99 languages", "99 Sprachen").to_string(),
        n if n <= 4 => model.languages.iter().map(|c| language_name(c)).collect::<Vec<_>>().join(", "),
        n => i18n::count(n as u64, "language", "languages", "Sprache", "Sprachen"),
    }
}

/// Five bars, the first `n` filled.
fn bars(n: u8, cx: &App) -> impl IntoElement {
    h_flex().gap_0p5().children((1..=5u8).map(|i| div().w(px(14.)).h(px(5.)).rounded_sm().bg(if i <= n { Brand::accent(cx) } else { cx.theme().border })))
}

#[track_caller]
fn rating(name: &str, n: u8, cx: &App) -> impl IntoElement {
    h_flex().gap_2().items_center().child(super::widgets::hint(name.to_string(), cx)).child(bars(n, cx))
}

pub fn render(m: &Model, cx: &App) -> Div {
    let c = &m.config.transcription;
    let active = models::selected(&c.model);
    let s = &m.settings;
    let pending = s.speech.as_ref().map(|j| j.id);
    let locked_model = m.policy.locked("transcription.model");
    let ram = local::ram_gb();

    // The language: models that hear it themselves have nothing to choose.
    let language_row = if active.languages_mode == Languages::Detects {
        row_i(Lucide::Languages, t("Language of your calls", "Sprache der Gespräche"),
            Some(t("{} detects the language anew for every call.", "{} erkennt die Sprache bei jedem Gespräch neu.").replace("{}", active.name).into()), div(), cx)
    } else {
        let mut codes = vec!["auto"];
        codes.extend(languages_of(active));
        let current = if codes.contains(&c.language.as_str()) { c.language.clone() } else { "auto".into() };
        // A model with fixed languages cannot listen for the language: "Automatic" then means the app's language.
        let hint = if active.languages_mode == Languages::Fixed {
            t("{} cannot tell the language itself: Automatic takes the app's language. Choose the language here for calls in another one.",
              "{} erkennt die Sprache nicht selbst: Automatisch nimmt die Sprache der App. Für Gespräche in einer anderen Sprache hier die Sprache wählen.")
                .replace("{}", active.name)
        } else {
            t("Automatic detects the language anew for every call.", "Automatisch erkennt die Sprache bei jedem Gespräch neu.").to_string()
        };
        row_i(Lucide::Languages, t("Language of your calls", "Sprache der Gespräche"),
            Some(hint.into()),
            select("language-of-meetings", language_name(&current), current, m.policy.locked("transcription.language"),
                move || codes.iter().map(|c| (c.to_string(), language_name(c))).collect(),
                |c, v| c.transcription.language = v), cx)
    };

    // The model list. A model that is being fetched shows the radio as chosen, the active one says so.
    let mut models_rows = Vec::new();
    let recommended = models::recommended_here(&m.config.general.language).0.id;
    for model in models::offered() {
        let is_active = model.id == active.id;
        let loading = s.speech.as_ref().filter(|j| j.id == model.id);
        let failed = s.speech_failed.as_ref().filter(|(id, _)| *id == model.id);
        let installed = model.installed();
        let checked = match pending {
            Some(p) => p == model.id,
            None => is_active,
        };
        let id = model.id;
        let mut facts = vec![languages_text(model)];
        if ram > 0 && u64::from(model.ram_gb) > ram {
            facts.push(t("needs {} GB of memory, this computer has {}", "braucht {} GB Arbeitsspeicher, dieser Rechner hat {}").replacen("{}", &model.ram_gb.to_string(), 1).replacen("{}", &ram.to_string(), 1));
        }
        if noforgetti_core::pace::slow(id) {
            facts.push(t("was slow on this computer", "war auf diesem Rechner langsam").to_string());
        }
        let head = Radio::new(SharedString::from(format!("speech-{id}")))
            .checked(checked)
            .disabled(locked_model || (pending.is_some() && pending != Some(id) && loading.is_none()))
            .on_click(move |_, window, cx| load_speech(model, window, cx))
            .child(
                // The radio makes its text column as wide as itself and puts the 16 px dot and 8 px gap in front, so
                // the column sticks out 24 px on the right: hold the text back by that much, or it runs to the edge.
                v_flex()
                    .gap_1()
                    .flex_1()
                    .min_w_0()
                    .pr(px(24.))
                    .child(
                        // As high as the kit's own first line, or the mark sits above the middle of the words.
                        h_flex()
                            .h(crate::theme::scaled(17.5))
                            .gap_2()
                            .child(Label::new(model.name).text_sm().font_medium())
                            .when(model.id == recommended, |el| el.child(super::badge(t("Recommended", "Empfohlen"), cx)))
                            .when(is_active && pending.is_some(), |el| el.child(super::badge(t("Active until the download has finished", "Aktiv, bis der Download fertig ist"), cx))),
                    )
                    .child(super::widgets::hint(model.about().to_string(), cx))
                    .child(h_flex().pt_1().gap_x_4().gap_y_1().flex_wrap().child(rating(t("Accuracy", "Genauigkeit"), model.accuracy, cx)).child(rating(t("Speed", "Tempo"), model.tempo(), cx))),
            );
        // Under the radio, outside it: its buttons must not also choose the model.
        let state: AnyElement = if let Some(job) = loading {
            let percent = job.progress.percent().unwrap_or(0);
            h_flex().gap_3().items_center()
                .child(div().flex_1().child(Progress::new(SharedString::from(format!("speech-progress-{id}"))).value(f32::from(percent)).h_2()))
                .child(muted(format!("{} {}", t("Downloading …", "Lädt …"), job.progress.text()), cx))
                .child(Button::new(SharedString::from(format!("speech-cancel-{id}"))).label(t("Cancel", "Abbrechen")).small().outline()
                    .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.cancel_speech(cx))))
                .into_any_element()
        } else if let Some((_, why)) = failed {
            v_flex().gap_1()
                .child(h_flex().gap_3().items_center()
                    .child(Label::new(t("Download failed", "Download fehlgeschlagen")).text_sm().text_color(cx.theme().danger))
                    .child(Button::new(SharedString::from(format!("speech-retry-{id}"))).label(t("Try again", "Erneut versuchen")).small().outline()
                        .on_click(move |_, window, cx| load_speech(model, window, cx))))
                .child(muted(why.clone(), cx))
                .into_any_element()
        } else if installed {
            facts.push(t("downloaded", "geladen").to_string());
            h_flex().gap_3().items_center().justify_between()
                .child(super::widgets::hint(facts.join(" · "), cx))
                .when(!is_active && pending.is_none() && !model.for_everyone(), |el| el.child(Button::new(SharedString::from(format!("speech-delete-{id}"))).label(t("Remove", "Entfernen")).small().outline()
                    .on_click(move |_, window, cx| {
                        let size = i18n::size(models::size_on_disk(models::get(id).unwrap_or(&models::SPEECH[0])));
                        confirm(window, cx,
                            t("Remove {}?", "{} entfernen?").replace("{}", model_name(id)),
                            t("This frees {}. It is downloaded again when you choose it.", "Das gibt {} frei. Es wird neu geladen, wenn du es wieder auswählst.").replace("{}", &size),
                            t("Remove", "Entfernen"), true,
                            move |_, cx| app::model(cx).update(cx, |m, cx| m.delete_speech(id, cx)));
                    })))
                .into_any_element()
        } else {
            facts.push(format!("{}, {}", i18n::size(model.size()), t("downloads when chosen", "lädt bei Auswahl")));
            super::widgets::hint(facts.join(" · "), cx).into_any_element()
        };
        models_rows.push(wide_row(v_flex().gap_2().child(head).child(div().pl(px(24.)).child(state))));
    }

    let mut language_rows = vec![language_row];
    if active.takes_verbatim() {
        language_rows.push(switch_row(Lucide::Quote, t("Every word as spoken", "Jedes Wort wie gesprochen"),
            Some(t("Also writes “um” and words said twice, for interviews in research. Off: a text that reads well.", "Schreibt auch „äh“ und doppelte Wörter mit, etwa für Interviews in der Forschung. Aus: ein Text, der sich gut liest.").into()),
            switch(m, "transcription.verbatim", c.verbatim, |c, v| c.transcription.verbatim = v), cx));
    }

    // Speakers.
    let voices_open = s.is_open("voices");
    let mut speaker_rows = vec![
        switch_row(Lucide::Users, t("Tell speakers apart", "Sprecher unterscheiden"),
            Some(t("Splits the others into “Participant 1”, “Participant 2”. One click in the note names them.", "Teilt die anderen in „Teilnehmer 1“, „Teilnehmer 2“ auf. Ein Klick in der Notiz gibt ihnen Namen.").into()),
            switch(m, "transcription.separate_speakers", c.separate_speakers, |c, v| c.transcription.separate_speakers = v), cx),
    ];
    if c.separate_speakers {
        speaker_rows.push(switch_row(Lucide::AudioLines, t("Recognise voices", "Stimmen wiedererkennen"),
            Some(t("Stores voiceprints on this computer, also of speakers without a name yet, for 90 days. Only for people who agree.", "Speichert Stimmabdrücke auf diesem Rechner, 90 Tage lang auch von Sprechern, die noch keinen Namen haben. Nur bei Menschen, die einverstanden sind.").into()),
            switch(m, "transcription.remember_voices", c.remember_voices, |c, v| c.transcription.remember_voices = v), cx));
    }
    // Each person once; and saved voices can be seen and forgotten also while nothing is recognised.
    let library = VoiceLibrary::load();
    let mut voices: Vec<String> = library.voices().iter().map(|v| v.name.clone()).collect();
    voices.sort();
    voices.dedup();
    if (c.separate_speakers && c.remember_voices) || !voices.is_empty() {
        speaker_rows.push(row_i(Lucide::UserRound, t("Stored voices", "Gespeicherte Stimmen"),
            Some(if voices.is_empty() { t("None yet.", "Noch keine.").into() } else { i18n::count(voices.len() as u64, "voice", "voices", "Stimme", "Stimmen").into() }),
            if voices.is_empty() { div().into_any_element() } else { opener("voices", t("Manage", "Verwalten").to_string(), voices_open).into_any_element() }, cx));
        if voices_open {
            for (i, name) in voices.into_iter().enumerate() {
                let forget = name.clone();
                speaker_rows.push(row(name, None, Button::new(("forget-voice", i)).label(t("Forget", "Vergessen")).small().outline().on_click(move |_, window, cx| {
                    let forget = forget.clone();
                    confirm(window, cx,
                        t("Forget the voice of {}?", "Stimme von {} vergessen?").replace("{}", &forget),
                        t("The voiceprint is deleted from this computer. Names already written in notes stay.", "Der Stimmabdruck wird von diesem Rechner gelöscht. Namen, die schon in Notizen stehen, bleiben.").to_string(),
                        t("Forget", "Vergessen"), true,
                        move |_, _| {
                            let _ = VoiceLibrary::update(|l| {
                                l.forget(&forget);
                            });
                        });
                }), cx));
            }
        }
    }
    let recent = library.recent_prints();
    if recent > 0 {
        speaker_rows.push(row_i(Lucide::UserRound, t("Voices from recent conversations", "Stimmen aus letzten Gesprächen"),
            Some(t("{}, so that you can save them when you name a speaker. Each goes after 90 days.", "{}, damit du sie beim Benennen merken kannst. Jede verschwindet nach 90 Tagen.")
                .replace("{}", &i18n::count(recent as u64, "voiceprint", "voiceprints", "Stimmabdruck", "Stimmabdrücke")).into()),
            Button::new("forget-recent-voices").label(t("Forget", "Vergessen")).small().outline().on_click(|_, window, cx| {
                confirm(window, cx,
                    t("Forget the voices from recent conversations?", "Stimmen aus letzten Gesprächen vergessen?").to_string(),
                    t("Their voiceprints are deleted from this computer. Notes and saved voices stay.", "Ihre Stimmabdrücke werden von diesem Rechner gelöscht. Notizen und gespeicherte Stimmen bleiben.").to_string(),
                    t("Forget", "Vergessen"), true,
                    |_, _| {
                        let _ = VoiceLibrary::update(|l| l.forget_recent());
                    });
            }), cx));
    }

    // Storage.
    let unused: Vec<_> = models::unused(&c.model).into_iter().filter(|u| Some(u.id) != pending).collect();
    let total: u64 = models::SPEECH.iter().map(models::size_on_disk).sum();
    let unused_size: u64 = unused.iter().map(|u| models::size_on_disk(u)).sum();
    let storage_text = if unused.is_empty() {
        t("Only the model in use is on this computer.", "Auf diesem Rechner liegt nur das Modell, das gerade genutzt wird.").to_string()
    } else {
        t("{}, of which {} unused.", "{}, davon {} ungenutzt.").replacen("{}", &i18n::size(total), 1).replacen("{}", &i18n::size(unused_size), 1)
    };

    page(t("Transcription", "Transkription"),
        Some(t("The recording becomes text. This always happens on this computer, without the internet too.",
               "Aus der Aufnahme wird Text. Das passiert immer auf diesem Rechner, auch ohne Internet.")), cx)
        .child(group(Some(t("Language", "Sprache")), m.policy.locked("transcription.language"), language_rows, cx))
        .child(group(Some(t("Speech model", "Sprachmodell")), locked_model, models_rows, cx))
        .child(group(Some(t("Speakers", "Sprecher")), false, speaker_rows, cx))
        .child(group(Some(t("Word list", "Wortliste")), m.policy.locked("transcription.vocabulary"), vec![
            row_i(Lucide::Tags, t("Names and technical terms", "Namen und Fachbegriffe"), Some(t("Whatever often comes out wrong, one term per line.", "Was oft falsch ankommt, ein Begriff pro Zeile.").into()), div(), cx),
            wide_row(Textarea::new(&ui(cx).vocabulary).field(cx).aria_label(t("Names and technical terms", "Namen und Fachbegriffe")).disabled(m.policy.locked("transcription.vocabulary"))),
            wide_row(muted(if active.takes_vocabulary() {
                t("{} listens out for these words, and the summary spells them this way.", "{} achtet gezielt auf diese Wörter, und die Zusammenfassung schreibt sie so.")
            } else {
                t("{} cannot listen out for words: the list fixes their spelling and helps the summary. Parakeet uses it best.", "{} kann nicht gezielt auf Wörter achten: Die Liste korrigiert die Schreibweise und hilft der Zusammenfassung. Am meisten bringt sie mit Parakeet.")
            }.replace("{}", active.name) + if m.config.transcription.vocabulary.len() > noforgetti_core::vocabulary::MAX_TERMS {
                t(" Your list is long: the first 200 terms count.", " Deine Liste ist lang: Es zählen die ersten 200 Einträge.")
            } else {
                ""
            }, cx)),
        ], cx))
        .child(group(Some(t("Storage", "Speicher")), false, vec![
            row_i(Lucide::HardDrive, t("Downloaded models", "Geladene Modelle"), Some(storage_text.into()),
                if unused.is_empty() { div().into_any_element() } else {
                    Button::new("delete-unused").label(t("Delete unused", "Ungenutzte löschen")).small().outline().on_click(move |_, window, cx| {
                        confirm(window, cx,
                            t("Delete unused speech models?", "Ungenutzte Sprachmodelle löschen?").to_string(),
                            t("This frees {}. They are downloaded again when you choose them.", "Das gibt {} frei. Sie werden neu geladen, wenn du sie wieder auswählst.").replace("{}", &i18n::size(unused_size)),
                            t("Delete", "Löschen"), true,
                            |_, cx| app::model(cx).update(cx, |m, cx| m.delete_unused_speech(cx)));
                    }).into_any_element()
                }, cx),
        ], cx))
}

/// A click on a model: one that has to be loaded first asks for that in offline mode.
fn load_speech(model: &'static SpeechModel, window: &mut Window, cx: &mut App) {
    let missing: u64 = models::missing(model, app::model(cx).read(cx).config.transcription.separate_speakers).iter().map(|f| f.size).sum();
    crate::offline::load_once(window, cx, model.name, missing, |m, cx| m.pick_speech(model.id, cx));
}

fn model_name(id: &str) -> &'static str {
    models::get(id).map_or("", |m| m.name)
}
