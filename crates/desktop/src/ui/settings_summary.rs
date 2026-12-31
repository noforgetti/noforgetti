//! The Summary page: who writes the summary (this computer, the ChatGPT plan, an API
//! key, Ollama), what each way needs, the templates, and the one-time consent for summaries in the background.

use super::widgets::Field as _;
use super::settings::{Pick, choice, confirm, menu, select};
use super::settings_state::{Test, ui};
use super::widgets::{group, muted, page, row, wide_row, row_i};
use crate::app::{self, Model, Tone};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogButtonProps, DialogId};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::label::Label;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::config::Config;
use noforgetti_core::i18n::{self, t};
use noforgetti_core::summary::templates::{self, Custom};
use noforgetti_core::summary::{self, Destination, api, chatgpt, local, secrets::Secrets};
use std::cell::Cell;
use std::rc::Rc;

/// Where the transcript would go with these settings: "OpenAI", "Claude", or `None` for this computer or nowhere.
fn recipient(c: &Config) -> Option<String> {
    match summary::destination(c) {
        Destination::Online(name) => Some(name),
        _ => None,
    }
}

/// After a change of provider: a different recipient does not inherit the consent given for another one, and
/// automatic summaries stay off until it is given again.
fn after_change(before: Option<String>, window: &mut Window, cx: &mut App) {
    let (after, auto) = {
        let c = &app::model(cx).read(cx).config;
        (recipient(c), c.summary.auto)
    };
    if after == before {
        return;
    }
    app::model(cx).update(cx, |m, cx| {
        m.settings.test = Test::Idle;
        m.set(cx, |c| {
            c.summary.background_consent = false;
            if after.is_some() && auto {
                c.summary.auto = false;
            }
        });
        m.refresh_models(cx);
    });
    if after.is_some() && auto {
        ask_consent(window, cx);
    }
}

/// Some of Ollama's models run at ollama.com: such a one is a new recipient, another one on this computer is not.
pub fn set_ollama_model(name: String, cx: &mut App) {
    app::model(cx).update(cx, |m, cx| {
        m.set(cx, |c| {
            let before = summary::destination(c);
            c.summary.ollama_model = name;
            c.summary.background_consent &= summary::destination(c) == before;
        })
    });
}

/// Every call is to be summarised, but where it would go now nobody agreed to: asked, instead of silently doing nothing.
pub fn check_consent(window: &mut Window, cx: &mut App) {
    let m = app::model(cx).read(cx);
    let c = &m.config;
    if c.summary.auto && !c.summary.background_consent && recipient(c).is_some() && !m.policy.locked("summary.auto") {
        app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.summary.auto = false));
        ask_consent(window, cx);
    }
}

/// "Nach jedem Gespräch sendet Noforgetti das Transkript im Hintergrund an …": Erlauben switches it on.
fn ask_consent(window: &mut Window, cx: &mut App) {
    let to = recipient(&app::model(cx).read(cx).config).unwrap_or_default();
    confirm(window, cx,
        t("Summarise every call automatically?", "Jedes Gespräch automatisch zusammenfassen?").to_string(),
        t("After every call Noforgetti sends the transcript to {} in the background and has it summarised there. You can switch it off here at any time.",
          "Nach jedem Gespräch sendet Noforgetti das Transkript im Hintergrund an {} und lässt es dort zusammenfassen. Du kannst das hier jederzeit wieder ausschalten.").replace("{}", &to),
        t("Allow", "Erlauben"), false,
        |_, cx| {
            app::model(cx).update(cx, |m, cx| m.set(cx, |c| {
                c.summary.background_consent = true;
                c.summary.auto = true;
            }));
        });
}

fn choose_provider(value: &'static str, window: &mut Window, cx: &mut App) {
    let before = recipient(&app::model(cx).read(cx).config);
    app::model(cx).update(cx, |m, cx| {
        m.set(cx, |c| {
            c.summary.provider = value.into();
            // The built-in model on first choice: the one that fits this computer.
            if value == "local" && c.summary.local_model.is_empty() {
                c.summary.local_model = local::recommended().id.into();
            }
        })
    });
    after_change(before, window, cx);
}

fn choose_api_provider(id: &'static str, window: &mut Window, cx: &mut App) {
    let before = recipient(&app::model(cx).read(cx).config);
    app::model(cx).update(cx, |m, cx| {
        m.settings.api_models.clear();
        // A model of the old provider means nothing to the new one.
        m.set(cx, |c| {
            c.summary.api_provider = id.into();
            c.summary.api_model = String::new();
        })
    });
    let hint = api::find(id).and_then(|p| p.default_model).unwrap_or("");
    ui(cx).api_model.clone().update(cx, |f, cx| {
        f.set_value("", window, cx);
        f.set_placeholder(if hint.is_empty() { t("Model name", "Modellname") } else { hint }, window, cx);
    });
    after_change(before, window, cx);
}

pub fn render(m: &Model, cx: &App) -> Div {
    let c = &m.config.summary;
    let s = &m.settings;
    let provider_locked = m.policy.locked("summary.provider");
    let online_now = recipient(&m.config).is_some();
    let who = |id: &'static str, title: &str, desc: &str, badge: Option<&str>, value: &'static str| {
        choice(id, title, desc, badge, c.provider == value, provider_locked, move |window, cx| choose_provider(value, window, cx), cx)
    };

    let mut who_rows = Vec::new();
    // The built-in model needs a llama.cpp build that exists for this system.
    if local::supported() || c.provider == "local" {
        who_rows.push(who("sum-local", t("On this computer", "Auf diesem Rechner"),
            t("Nothing goes online. With a graphics chip, an hour of conversation takes about 5 to 20 minutes.", "Nichts geht ins Internet. Mit Grafikchip dauert eine Stunde Gespräch etwa 5 bis 20 Minuten."),
            Some(t("Private", "Privat")), "local"));
    }
    who_rows.push(who("sum-chatgpt", t("Your ChatGPT plan", "Dein ChatGPT-Abo"),
        t("No extra cost. The transcript goes to OpenAI for this.", "Ohne Zusatzkosten. Das Transkript geht dafür an OpenAI."), None, "chatgpt"));
    who_rows.push(who("sum-api", t("API key", "API-Schlüssel"),
        t("Claude, OpenAI, Gemini, Mistral and more. The transcript goes to the provider.", "Claude, OpenAI, Gemini, Mistral und weitere. Das Transkript geht an den Anbieter."), None, "api"));
    who_rows.push(who("sum-ollama", "Ollama",
        t("Local, as long as Ollama runs on this computer.", "Lokal, solange Ollama auf diesem Rechner läuft."), None, "ollama"));
    // The line the app must always be able to answer: where does the text go?
    let goes = match summary::destination(&m.config) {
        Destination::NotSet => t("Nothing is set up yet.", "Noch ist nichts eingerichtet.").to_string(),
        Destination::Computer => t("The transcript stays on this computer.", "Das Transkript bleibt auf diesem Rechner.").to_string(),
        Destination::Online(name) => t("The transcript goes to {}.", "Das Transkript geht an {}.").replace("{}", &name),
    };
    who_rows.push(wide_row(v_flex().gap_1()
        // The built-in model says so itself, right above.
        .when(c.provider != "local", |el| el.child(Label::new(goes).text_sm().font_medium()))
        .child(super::widgets::hint(t("Also applies to “Ask” and “Translate”.", "Gilt auch für „Fragen“ und „Übersetzen“."), cx))));

    let mut p = page(t("Summary", "Zusammenfassung"),
        Some(t("At the top of every note: a short version, decisions, action items, and what was discussed by topic. Marked as AI-generated.",
               "Oben in jeder Notiz: Kurzfassung, Entscheidungen, Aufgaben und alles Besprochene nach Themen. Als KI-erstellt gekennzeichnet.")), cx)
        .child(group(None, m.policy.locked("summary.auto"), vec![
            super::settings::switch_row(Lucide::Sparkles, t("Summarise every call", "Jedes Gespräch zusammenfassen"),
                Some(t("Otherwise with “Summarise” in the note.", "Sonst über „Zusammenfassen“ in der Notiz.").into()),
                super::settings::Calm::new("summary.auto").checked(c.auto).disabled(m.policy.locked("summary.auto")).on_click(move |on: &bool, window, cx| {
                    let on = *on;
                    let needs_consent = on && {
                        let c = &app::model(cx).read(cx).config;
                        recipient(c).is_some() && !c.summary.background_consent
                    };
                    if needs_consent {
                        ask_consent(window, cx);
                    } else {
                        app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.summary.auto = on));
                    }
                }), cx),
        ], cx))
        .child(group(Some(t("Who writes the summary", "Wer zusammenfasst")), provider_locked, who_rows, cx));

    p = match c.provider.as_str() {
        "local" => p.child(local_group(m, cx)),
        "chatgpt" => p.child(chatgpt_group(m, cx)).child(test_group(m, cx)),
        "api" => p.child(api_group(m, cx)).child(test_group(m, cx)),
        "ollama" => p.child(ollama_group(m, cx)).child(test_group(m, cx)),
        _ => p,
    };
    let _ = (s, online_now);
    p.child(templates_group(m, cx))
}

// ---- Built-in model -----------------------------------------------------------------------------------------------

fn local_group(m: &Model, cx: &App) -> Div {
    let s = &m.settings;
    let ram = local::ram_gb();
    let used = local::model(&m.config.summary.local_model).id;
    let recommended = local::recommended().id;
    let mut rows = Vec::new();
    for model in local::MODELS.iter() {
        let id = model.id;
        let installed = local::is_installed(model);
        let loading = s.llm.as_ref().filter(|j| j.id == id);
        let mut facts = Vec::new();
        if id == recommended {
            facts.push(t("recommended for this computer", "empfohlen für diesen Rechner").to_string());
        }
        facts.push(i18n::size(if installed { model.bytes } else { local::download_size(model).max(model.bytes) }));
        if id == "qwen3.5-9b" {
            facts.push(t("more accurate, takes longer", "genauer, dauert länger").to_string());
        }
        facts.push(t("needs {}\u{a0}GB of memory", "braucht {}\u{a0}GB Arbeitsspeicher").replace("{}", &model.ram_gb.to_string()));
        if ram > 0 && model.ram_gb > ram {
            facts.push(t("this computer has {} GB", "dieser Rechner hat {} GB").replace("{}", &ram.to_string()));
        }
        let remove = Button::new(SharedString::from(format!("llm-remove-{id}"))).label(t("Remove", "Entfernen")).small().outline().on_click(move |_, window, cx| {
            let bytes = local::MODELS.iter().find(|m| m.id == id).map_or(0, |m| m.bytes);
            confirm(window, cx,
                t("Remove the built-in model?", "Das eingebaute Modell entfernen?").to_string(),
                t("This frees {}. Summaries and “Ask” then only work again once you download it again or choose another way. Noforgetti does not switch by itself.",
                  "Das gibt {} frei. Zusammenfassungen und „Fragen“ gehen dann erst wieder, wenn du es neu lädst oder einen anderen Weg wählst. Von selbst wechselt Noforgetti nicht.").replace("{}", &i18n::size(bytes)),
                t("Remove", "Entfernen"), true,
                move |_, cx| app::model(cx).update(cx, |m, cx| m.remove_llm(id, cx)));
        });
        let control: AnyElement = if let Some(job) = loading {
            h_flex().gap_3().items_center()
                .child(muted(job.progress.text(), cx))
                .child(Button::new(SharedString::from(format!("llm-cancel-{id}"))).label(t("Cancel", "Abbrechen")).small().outline().on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.cancel_llm(cx))))
                .into_any_element()
        } else if installed {
            h_flex().gap_2().items_center()
                .when(id == used, |el| el.child(muted(t("In use", "Wird genutzt"), cx)))
                .when(id != used, |el| el.child(Button::new(SharedString::from(format!("llm-use-{id}"))).label(t("Use", "Nutzen")).small().outline()
                    .on_click(move |_, _, cx| app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.summary.local_model = id.into())))))
                .when(!local::for_everyone(model), |el| el.child(remove))
                .into_any_element()
        } else {
            // One button stands out, and only while there is no model yet.
            let first = id == recommended && !local::MODELS.iter().any(local::is_installed);
            Button::new(SharedString::from(format!("llm-load-{id}"))).label(t("Download", "Herunterladen")).small().map(|b| if first { b.primary() } else { b.outline() }).disabled(s.llm.is_some())
                .on_click(move |_, window, cx| crate::offline::load_once(window, cx, model.name, local::download_size(model), move |m, cx| m.install_llm(id, cx))).into_any_element()
        };
        rows.push(row(model.name, Some(facts.join(" · ").into()), control, cx));
        if let Some(job) = loading {
            rows.push(wide_row(v_flex().gap_1()
                .child(Progress::new(SharedString::from(format!("llm-progress-{id}"))).value(f32::from(job.progress.percent().unwrap_or(0))).h_2())
                .child(muted(t("Downloading in the background", "Lädt im Hintergrund"), cx))));
        }
        if let Some((_, why)) = s.llm_failed.as_ref().filter(|(f, _)| *f == id) {
            rows.push(wide_row(Label::new(format!("{}: {why}", t("Download failed", "Download fehlgeschlagen"))).text_sm().text_color(cx.theme().danger)));
        }
    }
    group(Some(t("Built-in model", "Eingebautes Modell")), false, rows, cx)
}

// ---- ChatGPT ----------------------------------------------------------------------------------------------------------

fn chatgpt_group(m: &Model, cx: &App) -> Div {
    let s = &m.settings;
    let signed_in = s.chatgpt_user.is_some();
    let signing_in = s.chatgpt_signing_in.is_some();
    let title = match &s.chatgpt_user {
        Some(user) => t("Signed in as {}", "Angemeldet als {}").replace("{}", user),
        None => t("Your ChatGPT plan", "Dein ChatGPT-Abo").to_string(),
    };
    let desc = if signing_in {
        t("Finish signing in in your browser …", "Schließe die Anmeldung in deinem Browser ab …").to_string()
    } else if let Some(note) = &s.chatgpt_note {
        note.clone()
    } else if signed_in {
        t("Uses your ChatGPT plan. The usage counts towards your plan's limits.", "Nutzt dein ChatGPT-Abo. Die Nutzung zählt zu den Limits deines Abos.").to_string()
    } else {
        t("Not signed in. Noforgetti never sees your password.", "Nicht angemeldet. Noforgetti sieht dein Passwort nie.").to_string()
    };
    let control: AnyElement = if signing_in {
        Button::new("gpt-cancel").label(t("Cancel", "Abbrechen")).small().outline().on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.chatgpt_cancel_sign_in(cx))).into_any_element()
    } else if signed_in {
        h_flex().gap_2()
            .child(Button::new("gpt-usage").label(t("Manage usage", "Nutzung verwalten")).small().outline().on_click(|_, _, cx| cx.open_url(chatgpt::USAGE_URL)))
            .child(Button::new("gpt-out").label(t("Sign out", "Abmelden")).small().outline().on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.chatgpt_sign_out(cx))))
            .into_any_element()
    } else {
        Button::new("gpt-in").label(t("Continue with ChatGPT", "Weiter mit ChatGPT")).small().primary()
            .tooltip(t("Opens chatgpt.com in the browser", "Öffnet chatgpt.com im Browser"))
            .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.chatgpt_sign_in(cx))).into_any_element()
    };
    let chosen = m.config.summary.chatgpt_model.clone();
    let label = if chosen.is_empty() {
        t("Automatic", "Automatisch").to_string()
    } else {
        s.chatgpt_models.iter().find(|(slug, _)| *slug == chosen).map_or(chosen.clone(), |(_, n)| n.clone())
    };
    let models = s.chatgpt_models.clone();
    let mut rows = vec![row(title, Some(desc.into()), control, cx)];
    if signed_in {
        rows.push(row(t("Model", "Modell"), Some(t("The models your plan offers. Automatic takes the first one.", "Die Modelle, die dein Abo anbietet. Automatisch nimmt das erste.").into()),
            select("gpt-model", label, chosen, m.policy.locked("summary.chatgpt_model"),
                move || std::iter::once((String::new(), t("Automatic", "Automatisch").to_string())).chain(models.iter().map(|(s, n)| (s.clone(), n.clone()))).collect(),
                |c, v| c.summary.chatgpt_model = v), cx));
    }
    group(Some(t("Your ChatGPT plan", "Dein ChatGPT-Abo")), false, rows, cx)
}

// ---- API key ------------------------------------------------------------------------------------------------------------

/// A text field with a list of known names next to it: the field always works, the list helps when there is one.
fn name_field(id: &'static str, field: &Entity<InputState>, names: Vec<String>, current: String, apply: fn(&mut Window, &mut App, String, &'static str), cx: &App) -> impl IntoElement {
    h_flex().gap_2().items_center()
        .child(div().w(crate::theme::scaled(200.)).child(Input::new(field).field(cx).aria_label(t("Model", "Modell"))))
        .when(!names.is_empty(), |el| {
            let field = field.clone();
            el.child(menu(id, t("List", "Liste"), false, move || {
                names.iter().map(|n| {
                    let (n, field) = (n.clone(), field.clone());
                    let checked = *n == current;
                    let pick: Pick = Rc::new({
                        let n = n.clone();
                        move |window: &mut Window, cx: &mut App| {
                            field.update(cx, |f, cx| f.set_value(n.clone(), window, cx));
                            apply(window, cx, n.clone(), id);
                        }
                    });
                    (n, checked, pick)
                }).collect()
            }))
        })
}

fn api_group(m: &Model, cx: &App) -> Div {
    let c = &m.config.summary;
    let s = &m.settings;
    let provider = api::find(&c.api_provider).unwrap_or(&api::PROVIDERS[0]);
    let custom = provider.id == "custom";
    let stored = Secrets::new().has(provider.id);
    let key_desc = if s.key_saved {
        t("Saved.", "Gespeichert.").to_string()
    } else if stored {
        t("Encrypted, for your user account only.", "Verschlüsselt, nur für dein Benutzerkonto.").to_string()
    } else if custom {
        t("Only if your server asks for one.", "Nur, wenn dein Server einen verlangt.").to_string()
    } else if provider.id == "anthropic" {
        t("Leave empty to use ANTHROPIC_API_KEY.", "Leer lassen, um ANTHROPIC_API_KEY zu nutzen.").to_string()
    } else {
        t("Create one in your {} account.", "Erstellst du in deinem Konto bei {}.").replace("{}", provider.name())
    };
    let key_url = provider.key_url;
    let current = provider.id;
    let key_control = h_flex().gap_2().items_center()
        .child(if stored {
            Button::new("key-remove").label(t("Remove", "Entfernen")).small().outline().on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.remove_api_key(cx))).into_any_element()
        } else if !key_url.is_empty() {
            Button::new("key-get").label(t("Get key", "Schlüssel holen")).small().outline().on_click(move |_, _, cx| cx.open_url(key_url)).into_any_element()
        } else {
            div().into_any_element()
        })
        .child(div().w(crate::theme::scaled(200.)).child(Input::new(&ui(cx).api_key).field(cx).aria_label(t("API key", "API-Schlüssel")).mask_toggle()));
    let model_desc = if s.api_models.is_empty() {
        t("The list appears once the key is saved; you can also type the name.", "Die Liste erscheint, sobald der Schlüssel gespeichert ist; du kannst den Namen auch eintippen.")
    } else {
        t("The models your key may use.", "Die Modelle, die dein Schlüssel nutzen darf.")
    };
    let mut rows = vec![
        row(t("Provider", "Anbieter"), None,
            menu("api-provider", provider.name(), m.policy.locked("summary.api_provider"), move || {
                api::PROVIDERS.iter().map(|p| {
                    let id = p.id;
                    let pick: Pick = Rc::new(move |window: &mut Window, cx: &mut App| choose_api_provider(id, window, cx));
                    (p.name().to_string(), id == current, pick)
                }).collect()
            }), cx),
    ];
    if custom {
        rows.push(row(t("Address", "Adresse"), Some(t("LM Studio, vLLM or any server with an OpenAI interface.", "LM Studio, vLLM oder ein anderer Server mit OpenAI-Schnittstelle.").into()),
            div().w(crate::theme::scaled(220.)).child(Input::new(&ui(cx).custom_endpoint).field(cx).aria_label(t("Address", "Adresse"))), cx));
    }
    rows.push(row(t("API key", "API-Schlüssel"), Some(key_desc.into()), key_control, cx));
    rows.push(row(t("Model", "Modell"), Some(model_desc.into()),
        name_field("api-models", &ui(cx).api_model, s.api_models.clone(), c.api_model.clone(), |_, cx, n, _| {
            app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.summary.api_model = n));
        }, cx), cx));
    group(Some(t("API key", "API-Schlüssel")), false, rows, cx)
}

// ---- Ollama -----------------------------------------------------------------------------------------------------------

fn ollama_group(m: &Model, cx: &App) -> Div {
    let c = &m.config.summary;
    group(Some("Ollama"), false, vec![
        row(t("Address", "Adresse"), Some(t("Where Ollama runs, usually on this computer.", "Wo Ollama läuft, meist auf diesem Rechner.").into()),
            div().w(crate::theme::scaled(220.)).child(Input::new(&ui(cx).ollama_url).field(cx).aria_label(t("Address", "Adresse"))), cx),
        row(t("Model", "Modell"), Some(t("Download it once with: ollama pull <model>", "Einmalig laden mit: ollama pull <Modell>").into()),
            name_field("ollama-models", &ui(cx).ollama_model, m.settings.ollama_models.clone(), c.ollama_model.clone(), |window, cx, n, _| {
                set_ollama_model(n, cx);
                check_consent(window, cx);
            }, cx), cx),
    ], cx)
}

// ---- Test -----------------------------------------------------------------------------------------------------------------

fn test_group(m: &Model, cx: &App) -> Div {
    let idle = matches!(m.settings.test, Test::Idle);
    let mut rows = vec![row_i(Lucide::Plug, t("Test connection", "Verbindung testen"),
        Some(match &m.settings.test {
            Test::Running => t("Testing …", "Wird geprüft …"),
            _ => t("Sends no transcript.", "Sendet kein Transkript."),
        }.into()),
        Button::new("test-connection").label(t("Test", "Testen")).small().outline().loading(matches!(m.settings.test, Test::Running)).disabled(matches!(m.settings.test, Test::Running))
            .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.test_summary(cx))), cx)];
    match &m.settings.test {
        Test::Done(None) => rows.push(wide_row(Label::new(t("Works. Summaries are ready to go.", "Funktioniert. Zusammenfassungen sind startklar.")).text_sm().text_color(cx.theme().success))),
        Test::Done(Some(why)) => rows.push(wide_row(Label::new(why.clone()).text_sm().text_color(cx.theme().danger))),
        _ => {}
    }
    let _ = idle;
    group(None, false, rows, cx)
}
// ---- Templates ----------------------------------------------------------------------------------------------------------

fn templates_group(m: &Model, cx: &App) -> Div {
    let custom = templates::load_custom();
    let all = templates::all(&custom, i18n::german());
    let default = m.config.summary.default_template.clone();
    let default_name = all.iter().find(|t| t.id == default).map_or(default.clone(), |t| t.name.clone());
    let names: Vec<(String, String)> = all.iter().map(|t| (t.id.clone(), t.name.clone())).collect();
    let mut rows = vec![row_i(Lucide::LayoutTemplate, t("Default template", "Standardvorlage"), None,
        select("default-template", default_name, default, m.policy.locked("summary.default_template"), move || names.clone(), |c, v| c.summary.default_template = v), cx)];
    for tpl in &all {
        let desc = if !tpl.keywords.trim().is_empty() {
            t("For titles with: {}", "Für Titel mit: {}").replace("{}", tpl.keywords.trim())
        } else {
            // The sections it writes, from its "### Heading" lines.
            tpl.sections.lines().filter_map(|l| l.strip_prefix("### ")).collect::<Vec<_>>().join(", ")
        };
        let own = custom.iter().find(|c| c.id == tpl.id).cloned();
        let draft = own.clone().unwrap_or_else(|| Custom {
            id: String::new(),
            name: t("{} (own)", "{} (eigene)").replace("{}", &tpl.name),
            instructions: tpl.sections.clone(),
            keywords: tpl.keywords.clone(),
        });
        rows.push(row(tpl.name.clone(), Some(desc.into()),
            Button::new(SharedString::from(format!("tpl-{}", tpl.id))).label(if tpl.built_in { t("Adjust", "Anpassen") } else { t("Edit", "Bearbeiten") }).small().outline()
                .on_click(move |_, window, cx| edit_template(draft.clone(), window, cx)), cx));
    }
    rows.push(wide_row(h_flex().child(Button::new("tpl-new").label(t("New template", "Neue Vorlage")).small().outline().on_click(|_, window, cx| {
        let first = templates::all(&[], i18n::german()).into_iter().next().map(|t| t.sections).unwrap_or_default();
        edit_template(Custom { id: String::new(), name: String::new(), instructions: first, keywords: String::new() }, window, cx)
    }))));
    group(Some(t("Templates", "Vorlagen")), false, rows, cx)
}

/// The editor for one of the user's templates, in a dialog. "Löschen" asks first, and "Abbrechen" there closes
/// only that question: the editor stays open.
fn edit_template(draft: Custom, window: &mut Window, cx: &mut App) {
    let name = cx.new(|cx| InputState::new(window, cx).default_value(draft.name.clone()).placeholder(t("For example: Sprint review", "Zum Beispiel: Sprint-Review")));
    let words = cx.new(|cx| InputState::new(window, cx).default_value(draft.keywords.clone()).placeholder(t("client, offer", "Kunde, Angebot")));
    let text = cx.new(|cx| TextareaState::new(window, cx).rows(9).default_value(draft.instructions.clone()));
    let me: Rc<Cell<Option<DialogId>>> = Rc::new(Cell::new(None));
    let existing = !draft.id.is_empty();
    let title: SharedString = if existing { t("Edit template", "Vorlage bearbeiten") } else { t("New template", "Neue Vorlage") }.to_string().into();
    let id = draft.id.clone();
    let field = |label: &str, input: AnyElement, cx: &App| v_flex().gap_1().child(Label::new(label.to_string()).id(SharedString::from(label.to_string())).text_sm().font_medium().text_color(cx.theme().foreground)).child(input);
    let open_id = me.clone();
    let dialog = window.open_dialog(cx, move |dialog, _, cx| {
        let (name, words, text, id, me) = (name.clone(), words.clone(), text.clone(), id.clone(), open_id.clone());
        let delete = existing.then(|| {
            let (id, me) = (id.clone(), me.clone());
            Button::new("tpl-delete").label(t("Delete", "Löschen")).small().outline().on_click(move |_, window, cx| {
                let (id, me) = (id.clone(), me.clone());
                confirm(window, cx,
                    t("Delete this template?", "Diese Vorlage löschen?").to_string(),
                    t("Summaries already written with it stay.", "Schon geschriebene Zusammenfassungen bleiben.").to_string(),
                    t("Delete", "Löschen"), true,
                    move |window, cx| {
                        let mut all = templates::load_custom();
                        all.retain(|c| c.id != id);
                        let _ = templates::save_custom(&all);
                        app::model(cx).update(cx, |m, cx| {
                            if m.config.summary.default_template == id {
                                m.set(cx, |c| c.summary.default_template = templates::STANDARD.into());
                            }
                            cx.notify();
                        });
                        if let Some(d) = me.get() {
                            window.close_dialog_by_id(d, cx);
                        }
                    });
            })
        });
        let (n, w, t_) = (name.clone(), words.clone(), text.clone());
        let id_for_save = id.clone();
        dialog
            .title(title.clone())
            // What was typed is not lost by a click beside it.
            .overlay_closable(false)
            .w(px(448.))
            .child(
                v_flex().gap_3()
                    .child(field(t("Name", "Name"), Input::new(&name).field(cx).aria_label(t("Name", "Name")).into_any_element(), cx))
                    .child(field(t("Use when the title contains", "Verwenden, wenn der Titel enthält"), Input::new(&words).field(cx).aria_label(t("Use when the title contains", "Verwenden, wenn der Titel enthält")).into_any_element(), cx))
                    .child(field(t("What the summary should contain", "Was die Zusammenfassung enthalten soll"), Textarea::new(&text).field(cx).aria_label(t("What the summary should contain", "Was die Zusammenfassung enthalten soll")).into_any_element(), cx))
                    .child(muted(t("Write the sections as “### Heading”, each with a line on what belongs there. The language follows the note.",
                        "Schreib die Abschnitte als „### Überschrift“, jeweils mit einer Zeile, was hineingehört. Die Sprache richtet sich nach der Notiz."), cx))
                    .children(delete),
            )
            .button_props(DialogButtonProps::default().ok_text(t("Save", "Speichern")).cancel_text(t("Cancel", "Abbrechen")).show_cancel(true))
            .on_ok(move |_, _, cx| {
                let entry = Custom {
                    id: if id_for_save.is_empty() { templates::new_id() } else { id_for_save.clone() },
                    name: n.read(cx).value().trim().to_string(),
                    keywords: w.read(cx).value().trim().to_string(),
                    instructions: t_.read(cx).value().trim().to_string(),
                };
                if entry.name.is_empty() || entry.instructions.is_empty() {
                    app::model(cx).update(cx, |m, cx| {
                        m.say(Tone::Warning, t("A template needs a name and sections.", "Eine Vorlage braucht einen Namen und Abschnitte."));
                        cx.notify();
                    });
                    return false;
                }
                let mut all = templates::load_custom();
                match all.iter_mut().find(|c| c.id == entry.id) {
                    Some(old) => *old = entry,
                    None => all.push(entry),
                }
                if let Err(e) = templates::save_custom(&all) {
                    app::model(cx).update(cx, |m, cx| {
                        m.say(Tone::Error, format!("{e:#}"));
                        cx.notify();
                    });
                    return false;
                }
                app::model(cx).update(cx, |_, cx| cx.notify());
                true
            })
    });
    me.set(Some(dialog));
}
