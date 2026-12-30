//! Everything for a computer that stays offline: models taken from a stick or a folder, a folder with app and models for
//! such a computer, and the one download that a person allows by clicking on it while offline mode is on.

use crate::app::{self, Model, Tone};
use crate::ui::settings::confirm;
use crate::ui::settings_state::{Ev, run_job};
use gpui_kit::*;
use noforgetti_core::config::Config;
use noforgetti_core::download::Progress;
use noforgetti_core::i18n::{self, t};
use noforgetti_core::summary::local;
use noforgetti_core::{carry, models, paths, policy::Policy};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// Models come from a folder.
    Bring,
    /// App and models go into one.
    Pack,
}

/// Copying in progress, for the settings page.
pub struct Job {
    pub kind: Kind,
    pub progress: Progress,
    pub cancel: Arc<AtomicBool>,
}

/// The program as people carry it: on a Mac the app, otherwise the one file it is.
pub fn program() -> PathBuf {
    #[cfg(target_os = "macos")]
    if let Some(app) = crate::mac::bundle() {
        return crate::mac::where_opened(&app).unwrap_or(app);
    }
    std::env::current_exe().unwrap_or_default()
}

/// The models that came along: beside the program, or where the installer found them.
pub fn came_along() -> Option<PathBuf> {
    carry::beside(&program()).or_else(carry::remembered)
}

/// The very first start of a program that brought its models: it was packed for a computer without internet, so nothing goes
/// online from the first second on. The first page shows it, and it can be switched off there.
pub fn first_start(config: &mut Config) {
    let first = !config.onboarding.done && config.onboarding.step == 0 && !config.privacy.offline;
    if first && came_along().is_some() && !Policy::load().locked("privacy.offline") {
        config.privacy.offline = true;
        if let Err(e) = config.save() {
            log::warn!("settings not saved: {e:#}");
        }
        log::info!("models came along with the program: offline mode is on");
    }
}

/// Asks before the one download that offline mode is opened for; without offline mode it simply starts.
pub fn load_once(window: &mut Window, cx: &mut App, what: &str, size: u64, start: impl Fn(&mut Model, &mut Context<Model>) + 'static) {
    let model = app::model(cx);
    if !model.read(cx).config.privacy.offline || size == 0 {
        return model.update(cx, |m, cx| start(m, cx));
    }
    if model.read(cx).policy.locked("privacy.offline") {
        return model.update(cx, |m, cx| {
            m.say(Tone::Info, t("Your organisation has set offline mode. Models come from a stick or a folder: Settings → Privacy.", "Deine Organisation hat den Offline-Modus festgelegt. Modelle kommen von einem Stick oder aus einem Ordner: Einstellungen → Datenschutz."));
            cx.notify();
        });
    }
    confirm(
        window,
        cx,
        t("Go online once for {}?", "Für {} einmal ins Internet?").replace("{}", what),
        t(
            "Noforgetti downloads {} from Hugging Face and GitHub and opens no other connection. Offline mode stays on. You can also bring the model on a stick: Settings → Privacy.",
            "Noforgetti lädt {} von Hugging Face und GitHub und öffnet sonst keine Verbindung. Der Offline-Modus bleibt an. Du kannst das Modell auch auf einem Stick mitbringen: Einstellungen → Datenschutz.",
        )
        .replace("{}", &i18n::size(size)),
        t("Load once", "Einmal laden"),
        false,
        move |_, cx| app::model(cx).update(cx, |m, cx| start(m, cx)),
    );
}

/// Runs a download that a person asked for: past offline mode, but only to the models.
pub fn on_request<T>(run: impl FnOnce() -> T) -> T {
    noforgetti_core::http::fetching_models(run)
}

/// Offline mode goes off only after a question: a slip of the mouse must not open the way out.
pub fn switch(on: bool, window: &mut Window, cx: &mut App) {
    let set = |on: bool, cx: &mut App| app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.privacy.offline = on));
    if on {
        return set(true, cx);
    }
    confirm(
        window,
        cx,
        t("Turn off offline mode?", "Offline-Modus ausschalten?").to_string(),
        t(
            "Noforgetti may then look for updates and use what you have set up, such as a calendar or an online service for summaries. Audio still never leaves this computer.",
            "Noforgetti darf dann nach Updates suchen und benutzen, was du eingerichtet hast, etwa einen Kalender oder einen Online-Dienst für Zusammenfassungen. Audio verlässt diesen Rechner auch dann nie.",
        )
        .to_string(),
        t("Turn off", "Ausschalten"),
        false,
        move |_, cx| set(false, cx),
    );
}

/// Asks for a folder and hands it over.
fn pick(cx: &mut App, prompt: &'static str, then: impl FnOnce(&mut Model, PathBuf, &mut Context<Model>) + 'static) {
    let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(prompt.into()) });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = rx.await
            && let Some(folder) = paths.into_iter().next()
        {
            cx.update(|cx| app::model(cx).update(cx, |m, cx| then(m, folder, cx)));
        }
    })
    .detach();
}

/// "Von Stick oder Ordner…": the folder with the models, on the first start for its download, later for the settings.
pub fn pick_models(cx: &mut App) {
    pick(cx, t("Take models", "Modelle nehmen"), |m, folder, cx| m.take_models(folder, cx));
}

pub fn pick_pack_folder(cx: &mut App) {
    pick(cx, t("Pack here", "Hier packen"), |m, folder, cx| m.pack_for_offline(folder, cx));
}

impl Model {
    /// Models from `folder`, wherever they are asked for.
    pub fn take_models(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        if carry::look(&folder).is_empty() {
            self.say(Tone::Warning, t("There are no models for Noforgetti in this folder.", "In diesem Ordner liegen keine Modelle für Noforgetti."));
            return cx.notify();
        }
        if self.config.onboarding.done { self.bring_models(folder, cx) } else { self.start_from(folder, cx) }
    }

    /// Copies the models in `folder` into the app's own folder and uses them.
    pub fn bring_models(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        if self.settings.carrying.is_some() {
            return;
        }
        let stop = self.carry(Kind::Bring, cx);
        // Recordings that wait for a model: they go on by themselves once it is there.
        let lacked = !models::missing(models::selected(&self.config.transcription.model), self.config.transcription.separate_speakers).is_empty();
        run_job(
            cx,
            move |report: &dyn Fn(Progress)| {
                let found = carry::look(&folder);
                let new = found.size(&paths::models_dir());
                found.bring(&paths::models_dir(), report, &stop).map(|()| new).map_err(|e| format!("{e:#}"))
            },
            move |m, ev, cx| {
                let Some(result) = m.carried(ev, cx) else { return };
                match result {
                    Ok(0) => m.say(Tone::Info, t("These models are all here already.", "Diese Modelle sind alle schon da.")),
                    Ok(_) => {
                        // Chosen earlier, and only now is there one that can be used.
                        if let Some(model) = carry::usable(&m.config.transcription.model)
                            && !models::selected(&m.config.transcription.model).installed()
                            && !m.policy.locked("transcription.model")
                        {
                            m.set(cx, |c| c.transcription.model = model.id.into());
                        }
                        m.say(Tone::Success, t("The models are here and checked.", "Die Modelle sind da und geprüft."));
                        m.summarise_waiting();
                        carry::forget();
                        if lacked {
                            let failed: Vec<_> = m.jobs.iter().filter(|j| matches!(j.state, app::JobState::Failed(_))).map(|j| j.id).collect();
                            failed.into_iter().for_each(|id| m.retry_job(id, cx));
                        }
                    }
                    Err(e) => m.say(Tone::Error, e),
                }
                cx.notify();
            },
        );
    }

    /// What goes into a folder for another computer: the speech model in use, and the one for summaries if it is wanted.
    /// The other computer may be a weaker one: beside the large Cohere goes the small one, and it takes what suits it.
    pub fn load_to_pack(&self) -> carry::Load {
        let speech = models::selected(&self.config.transcription.model);
        carry::Load {
            speech: std::iter::once(speech).chain(models::get("cohere-nano").filter(|_| speech.id == "cohere")).collect(),
            summaries: (local::supported() && self.settings.pack_summaries.unwrap_or_else(|| local::MODELS.iter().any(local::is_installed))).then(|| local::model(&self.config.summary.local_model)),
        }
    }

    /// Writes app, models and a short guide into `folder`.
    pub fn pack_for_offline(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        if self.settings.carrying.is_some() {
            return;
        }
        let load = self.load_to_pack();
        let stop = self.carry(Kind::Pack, cx);
        run_job(
            cx,
            move |report: &dyn Fn(Progress)| on_request(|| pack(&folder, &load, report, &stop)).map_err(|e| format!("{e:#}")),
            |m, ev, cx| {
                let Some(result) = m.carried(ev, cx) else { return };
                match result {
                    Ok(folder) => {
                        m.say(Tone::Success, t("The offline package is ready. On the other computer, open Noforgetti in it.", "Das Offline-Paket ist fertig. Öffne am anderen Rechner darin Noforgetti."));
                        cx.open_with_system(&folder);
                    }
                    Err(e) => m.say(Tone::Error, e),
                }
                cx.notify();
            },
        );
    }

    fn carry(&mut self, kind: Kind, cx: &mut Context<Self>) -> Arc<AtomicBool> {
        let cancel = Arc::new(AtomicBool::new(false));
        self.settings.carrying = Some(Job { kind, progress: Progress::default(), cancel: cancel.clone() });
        cx.notify();
        cancel
    }

    /// Shows how far it is; at the end the result, unless the user stopped it.
    fn carried<T>(&mut self, ev: Ev<Progress, T>, cx: &mut Context<Self>) -> Option<T> {
        match ev {
            Ev::Progress(p) => {
                if let Some(job) = &mut self.settings.carrying {
                    job.progress = p;
                }
                cx.notify();
                None
            }
            Ev::Done(result) => {
                let stopped = self.settings.carrying.take().is_some_and(|job| job.cancel.load(Ordering::Relaxed));
                cx.notify();
                (!stopped).then_some(result)
            }
        }
    }

    pub fn stop_carrying(&mut self, cx: &mut Context<Self>) {
        if let Some(job) = &self.settings.carrying {
            job.cancel.store(true, Ordering::Relaxed);
        }
        cx.notify();
    }
}

/// The name of the packed folder.
const PACKAGE: &str = "Noforgetti offline";

/// Packs app, models and guide into a folder of their own in `folder` and says where it is.
pub fn pack(folder: &Path, load: &carry::Load, report: impl Fn(Progress), cancel: &AtomicBool) -> anyhow::Result<PathBuf> {
    let package = if folder.file_name().is_some_and(|n| n == PACKAGE) { folder.to_path_buf() } else { folder.join(PACKAGE) };
    std::fs::create_dir_all(&package)?;
    load.pack(&package.join(carry::FOLDER), report, cancel)?;
    let program = put_program(&package)?;
    // Both languages, for whoever opens it there. With a mark and Windows' line ends every editor reads them.
    for (file, german) in [("Anleitung.txt", true), ("Read me.txt", false)] {
        std::fs::write(package.join(file), format!("\u{feff}{}", guide_text(&program, load.summaries.is_some(), german).replace('\n', "\r\n")))?;
    }
    log::info!("packed Noforgetti for a computer without internet");
    Ok(package)
}

fn put_program(package: &Path) -> anyhow::Result<String> {
    let program = program();
    #[cfg(target_os = "macos")]
    if program.extension().is_some_and(|e| e == "app") {
        let target = package.join("Noforgetti.app");
        let _ = std::fs::remove_dir_all(&target);
        let done = std::process::Command::new("/usr/bin/ditto").arg(&program).arg(&target).status()?;
        anyhow::ensure!(done.success(), "{}", t("Noforgetti could not be copied into the folder.", "Noforgetti ließ sich nicht in den Ordner kopieren."));
        return Ok("Noforgetti.app".into());
    }
    let arch = if noforgetti_core::arch::arm64() { "arm64" } else { "x64" };
    let name = format!("Noforgetti-{}-{arch}{}", env!("CARGO_PKG_VERSION"), std::env::consts::EXE_SUFFIX);
    std::fs::copy(&program, package.join(&name))?;
    Ok(name)
}

fn guide_text(program: &str, summaries: bool, german: bool) -> String {
    let t = |en: &'static str, de: &'static str| if german { de } else { en };
    let which = if cfg!(target_os = "macos") {
        t("a Mac with Apple silicon", "einen Mac mit Apple-Chip")
    } else if noforgetti_core::arch::arm64() {
        t("Windows on ARM", "Windows auf ARM")
    } else {
        t("Windows on Intel or AMD (x64)", "Windows auf Intel oder AMD (x64)")
    };
    let what = if summaries {
        t("the models for transcripts, speakers and summaries", "die Modelle für Transkripte, Sprecher und Zusammenfassungen")
    } else {
        t("the models for transcripts and speakers", "die Modelle für Transkripte und Sprecher")
    };
    let mut text = t(
        "Noforgetti for a computer without internet\n\nThis folder holds Noforgetti {version} for {which} and {what}.\n\n1. Bring the whole folder to the other computer, on a USB stick for example.\n2. Open {program} in it.\n3. On the first page “Completely offline” is switched on. Click “Let's go”: the models are copied from this folder and checked. If the page does not say that the models are here, click “From a stick or folder…” and choose this folder.\n\nNoforgetti opens no connection to the internet at any point. For a new version, bring a new folder and open Noforgetti in it; settings and notes stay.\n",
        "Noforgetti für einen Rechner ohne Internet\n\nIn diesem Ordner liegen Noforgetti {version} für {which} und {what}.\n\n1. Bring den ganzen Ordner auf den anderen Rechner, etwa mit einem USB-Stick.\n2. Öffne darin {program}.\n3. Auf der ersten Seite ist „Komplett offline“ eingeschaltet. Klick auf „Los geht’s“: Die Modelle werden aus diesem Ordner übernommen und geprüft. Steht dort nicht, dass die Modelle beiliegen, klick auf „Von Stick oder Ordner…“ und wähle diesen Ordner.\n\nNoforgetti öffnet dabei zu keiner Zeit eine Verbindung ins Internet. Für eine neue Version bringst du einen neuen Ordner mit und öffnest darin Noforgetti; Einstellungen und Notizen bleiben.\n",
    )
    .to_string();
    if cfg!(windows) {
        text.push_str(t(
            "\nFor everyone on a computer, with offline mode fixed, as administrator:\n{program} --install --all-users --offline --silent\n",
            "\nFür alle Benutzer eines Rechners, mit festgelegtem Offline-Modus, als Administrator:\n{program} --install --all-users --offline --silent\n",
        ));
    }
    text.replace("{version}", env!("CARGO_PKG_VERSION")).replace("{which}", which).replace("{what}", what).replace("{program}", program)
}

/// `--offline-package <folder> [--model <id>]… [--with-summaries [model]]`: the same from the command line.
pub fn package_from_command_line(args: &[String]) -> Option<i32> {
    let after = |flag: &str| args.iter().position(|a| a.eq_ignore_ascii_case(flag)).map(|i| args.get(i + 1).filter(|a| !a.starts_with("--")).cloned());
    let folder = after("--offline-package")?;
    crate::cli::attach_console();
    let Some(folder) = folder else {
        eprintln!("Usage: --offline-package <folder> [--model <id>] [--with-summaries [qwen3.5-4b|qwen3.5-9b]]");
        return Some(2);
    };
    let config = Config::load();
    let named: Vec<&'static models::SpeechModel> = args.windows(2).filter(|w| w[0].eq_ignore_ascii_case("--model")).filter_map(|w| models::get(&w[1])).collect();
    let speech = if named.is_empty() { vec![models::selected(&config.transcription.model)] } else { named };
    let summaries = after("--with-summaries").filter(|_| local::supported()).map(|id| local::model(&id.unwrap_or(config.summary.local_model)));
    let load = carry::Load { speech, summaries };
    println!("{} ({})", t("Packing Noforgetti for a computer without internet …", "Packe Noforgetti für einen Rechner ohne Internet …"), i18n::size(load.size()));
    let last = std::cell::Cell::new(u8::MAX);
    let report = |p: Progress| {
        let percent = p.percent().unwrap_or(0) / 10 * 10;
        if last.replace(percent) != percent {
            println!("  {percent} %");
        }
    };
    match on_request(|| pack(Path::new(&folder), &load, report, &AtomicBool::new(false))) {
        Ok(package) => {
            println!("{}", package.display());
            Some(0)
        }
        Err(e) => {
            eprintln!("{e:#}");
            Some(1)
        }
    }
}
