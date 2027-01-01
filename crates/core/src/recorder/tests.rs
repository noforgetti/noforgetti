use super::*;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nf-rec-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Fake devices: one second of a tone on the microphone (48 kHz stereo, to exercise the resampler), and
/// no system.wav, so that side is silent.
fn fake_source(name: &str) -> PathBuf {
    let src = folder(name);
    std::fs::create_dir_all(&src).unwrap();
    let spec = hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(src.join("mic.wav"), spec).unwrap();
    for i in 0..48_000 * 4 {
        let v = ((i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * 8000.0) as i16;
        w.write_sample(v).unwrap();
        w.write_sample(v).unwrap();
    }
    w.finalize().unwrap();
    src
}

fn fake(src: &Path) -> Options {
    Options { fake_audio: Some(src.to_owned()), title: "Test".into(), ..Options::default() }
}

fn seconds(p: &Path) -> f64 {
    hound::WavReader::open(p).unwrap().duration() as f64 / RATE as f64
}

fn wait(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

#[test]
fn a_full_disk_is_called_that() {
    use std::io::ErrorKind::{NotFound, StorageFull};
    let _english = crate::i18n::test_language(false);
    assert_eq!(cannot_save(&StorageFull.into()), "The disk is full, so the recording cannot be saved. Free some space.");
    let gone = cannot_save(&NotFound.into());
    assert!(gone.starts_with("The recording cannot be saved. Is the drive still connected? ("), "{gone}");
}

#[test]
fn plays_test_files_into_two_aligned_tracks() {
    let (src, out) = (fake_source("src1"), folder("out1"));
    let started = std::time::Instant::now();
    let rec = Recording::start_with(&out, fake(&src)).unwrap();
    wait(1500);
    let events: Vec<Event> = rec.events.try_iter().collect();
    assert!(events.iter().any(|e| matches!(e, Event::Receiving)), "no Receiving event");
    let levels = events.iter().filter(|e| matches!(e, Event::Levels { .. })).count();
    // About ten a second. A busy machine stretches the 1.5 s wait and every tick, so the upper bound follows the clock
    // and the lower one only asks for a meter that moves.
    let waited = started.elapsed().as_secs_f64();
    assert!(levels >= 4 && levels as f64 <= waited * 10.0 + 4.0, "about ten Levels a second, got {levels} in {waited:.1} s");
    assert!(events.iter().any(|e| matches!(e, Event::Levels { mic, system } if *mic > 0.05 && *system == 0.0)), "the tone is not on the mic meter");
    assert!(rec.is_receiving());
    let tracks = rec.stop().unwrap();

    let (mic, system) = (seconds(&tracks.mic), seconds(&tracks.system));
    assert!((mic - system).abs() < 0.05, "tracks differ: {mic} vs {system}");
    assert!(mic >= 1.4 && (mic - tracks.duration).abs() < 0.05, "{mic} vs {}", tracks.duration);
    let loud = hound::WavReader::open(&tracks.mic).unwrap().samples::<i16>().filter(|s| s.as_ref().unwrap().abs() > 1000).count();
    assert!(loud > RATE as usize / 2, "the tone did not arrive: {loud}");
    let s = Session::load(&out).unwrap();
    assert_eq!((s.state, s.title.as_str()), (State::Stopped, "Test"));
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn without_the_microphone_the_recording_goes_on_and_holds_nothing_of_it() {
    let (src, out) = (fake_source("src-mute"), folder("out-mute"));
    std::fs::copy(src.join("mic.wav"), src.join("system.wav")).unwrap();
    let rec = Recording::start_with(&out, fake(&src)).unwrap();
    wait(700);
    rec.record_microphone(false);
    let off = rec.elapsed();
    wait(900);
    rec.record_microphone(true);
    let on = rec.elapsed();
    wait(700);
    let tracks = rec.stop().unwrap();
    let samples = |p: &Path| hound::WavReader::open(p).unwrap().samples::<i16>().map(|s| s.unwrap()).collect::<Vec<_>>();
    let (mic, system) = (samples(&tracks.mic), samples(&tracks.system));
    let loud = |track: &[i16], from: f64, to: f64| track[(from * RATE as f64) as usize..(to * RATE as f64) as usize].iter().any(|s| s.abs() > 300);
    assert!((mic.len() as f64 - system.len() as f64).abs() < RATE as f64 / 20.0, "the tracks stay in step");
    assert!(loud(&mic, 0.1, off - 0.15) && loud(&mic, on + 0.05, on + 0.4), "before and after");
    // What was on its way when the click came is left out, too, so the silence may begin a moment earlier, never later.
    assert!(!loud(&mic, off + 0.01, on - 0.01), "nothing in between");
    assert!(loud(&system, off, on), "the others are recorded all the time");
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn pause_keeps_its_times_and_leaves_the_gap_out_of_the_audio() {
    let (src, out) = (fake_source("src2"), folder("out2"));
    // The expected lengths come from the clock, not from the sleeps: on a busy machine a sleep of 600 ms can take
    // much longer, and the recording rightly counts what really passed, from the moment it was asked for.
    let started = std::time::Instant::now();
    let rec = Recording::start_with(&out, fake(&src)).unwrap();
    wait(600);
    rec.pause();
    let first = started.elapsed().as_secs_f64();
    assert!(rec.is_paused());
    wait(1200);
    let frozen = rec.elapsed();
    wait(300);
    assert!((rec.elapsed() - frozen).abs() < 0.001, "the clock runs while paused");
    let resumed = std::time::Instant::now();
    rec.resume();
    wait(600);
    let tracks = rec.stop().unwrap();
    let active = first + resumed.elapsed().as_secs_f64();

    assert!(tracks.duration > 1.0 && tracks.duration <= active + 0.3, "{} of {active} s active", tracks.duration);
    assert!((seconds(&tracks.mic) - tracks.duration).abs() < 0.05);
    assert!((seconds(&tracks.system) - tracks.duration).abs() < 0.05);
    assert_eq!(tracks.pauses.len(), 1);
    let p = &tracks.pauses[0];
    assert!(p.at >= 0.4 && p.at <= first + 0.3, "{} of {first} s before the pause", p.at);
    assert!(p.to.is_some_and(|to| to >= p.from));
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&out);
}

/// The user pauses, forgets it, and no other call is recorded beside this one.
#[test]
fn a_forgotten_pause_is_mentioned_and_ends_after_hours() {
    let (src, out) = (fake_source("src-forgotten"), folder("out-forgotten"));
    std::fs::create_dir_all(&out).unwrap();
    let clock = std::sync::Arc::new(Clock::manual());
    let (events_tx, events) = channel();
    let (ctl, ctl_rx) = channel();
    let engine = Engine::new(&out, fake(&src), clock.clone(), Default::default(), events_tx, Default::default()).unwrap();
    let recorder = std::thread::spawn(move || engine.run(ctl_rx));
    let told = |wanted: &str| {
        let end = Instant::now() + Duration::from_secs(5);
        while let Ok(event) = events.recv_timeout(end.saturating_duration_since(Instant::now())) {
            if format!("{event:?}") == wanted {
                return true;
            }
        }
        false
    };
    clock.advance(1.0);
    for minutes in [9.0, 12.0] {
        clock.pause();
        ctl.send(Cmd::Pause).unwrap();
        clock.advance(minutes * 60.0);
        wait(300);
        if minutes > 10.0 {
            assert!(told("Warning(Paused)"));
        } else {
            assert!(!events.try_iter().any(|e| matches!(e, Event::Warning(Warning::Paused))), "a short break");
        }
        clock.resume();
        ctl.send(Cmd::Resume).unwrap();
        clock.advance(1.0);
    }
    assert!(told("WarningEnded(Paused)"));
    // Away for the rest of the day: it ends where the last pause began, with the two before it.
    clock.pause();
    ctl.send(Cmd::Pause).unwrap();
    wait(300);
    clock.advance(4.0 * 3600.0);
    let tracks = recorder.join().unwrap().unwrap().unwrap();
    assert_eq!((tracks.duration, tracks.pauses.len()), (3.0, 2));
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn a_crash_loses_only_the_last_moments() {
    let (src, out) = (fake_source("src3"), folder("out3"));
    let rec = Recording::start_with(&out, fake(&src)).unwrap();
    rec.set_title("Crashy");
    wait(2500);
    rec.crash_for_test();

    // Exactly what a killed app leaves: a session still saying "recording" and files nobody finalised.
    let found = find_waiting(folders(out.parent().unwrap()));
    let ours = found.iter().find(|u| u.dir == out).expect("the crashed recording is not found");
    assert_eq!((ours.session.title.as_str(), ours.session.state), ("Crashy", State::Recording));
    assert!(hound::WavReader::open(out.join("mic.wav")).unwrap().duration() == 0, "header unexpectedly final");

    let tracks = recover(&out).unwrap();
    assert!(tracks.duration > 1.5, "{}", tracks.duration);
    assert!((seconds(&tracks.mic) - seconds(&tracks.system)).abs() < 1e-6);
    assert!((seconds(&tracks.mic) - tracks.duration).abs() < 1e-6);
    assert!(find_waiting(folders(out.parent().unwrap())).iter().all(|u| u.dir != out || u.session.state == State::Stopped));
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn discard_deletes_everything() {
    let (src, out) = (fake_source("src4"), folder("out4"));
    let rec = Recording::start_with(&out, fake(&src)).unwrap();
    wait(400);
    rec.discard().unwrap();
    assert!(!out.exists());
    let _ = std::fs::remove_dir_all(&src);
}

#[test]
fn stops_by_itself_at_the_maximum_length() {
    let (src, out) = (fake_source("src5"), folder("out5"));
    let rec = Recording::start_with(&out, Options { max_hours: 1.0 / 3600.0, ..fake(&src) }).unwrap(); // one second
    // Wait for the event, not for a fixed time: on a busy machine it can come seconds late.
    let started = std::time::Instant::now();
    while !matches!(rec.events.recv_timeout(std::time::Duration::from_secs(20)).expect("it did not stop by itself"), Event::MaxLength) {
        assert!(started.elapsed().as_secs() < 20, "it did not stop by itself");
    }
    let took = started.elapsed().as_secs_f64();
    assert_eq!(Session::load(&out).unwrap().state, State::Stopped, "not finalised by itself");
    let tracks = rec.stop().unwrap();
    // The limit is checked between audio blocks; under load the last block may land a little later.
    assert!(tracks.duration > 0.9 && tracks.duration <= took.max(1.0) + 0.5, "{} of {took} s", tracks.duration);
    assert!((seconds(&tracks.mic) - tracks.duration).abs() < 0.05);
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn a_decision_and_title_reach_the_session_file() {
    let (src, out) = (fake_source("src6"), folder("out6"));
    let rec = Recording::start_with(&out, Options { decision: Decision::Pending, ..fake(&src) }).unwrap();
    assert_eq!(Session::load(&out).unwrap().decision, Decision::Pending);
    rec.set_decision(Decision::Kept);
    rec.set_title("1:1 mit Mia");
    // It is written to the disk itself, and a busy one takes its time.
    let started = std::time::Instant::now();
    let saved = || Session::load(&out).is_ok_and(|s| (s.decision, s.title.as_str()) == (Decision::Kept, "1:1 mit Mia"));
    while !saved() {
        assert!(started.elapsed().as_secs() < 20, "{:?}", Session::load(&out));
        wait(50);
    }
    rec.discard().unwrap();
    let _ = std::fs::remove_dir_all(&src);
}

/// Real devices; run with `cargo test -p noforgetti-core recorder -- --ignored --nocapture --test-threads=1`.
#[test]
#[ignore = "needs a microphone and a playback device"]
fn live_records_five_seconds_from_real_devices() {
    let out = folder("live1");
    // The audio counts from the moment the devices open, and opening them takes a while.
    let begun = std::time::Instant::now();
    let rec = Recording::start_with(&out, Options { fake_audio: None, ..Options::default() }).unwrap();
    wait(5000);
    let events: Vec<Event> = rec.events.try_iter().collect();
    println!("receiving: {}", rec.is_receiving());
    let peak = events.iter().fold((0f32, 0f32), |m, e| match e {
        Event::Levels { mic, system } => (m.0.max(*mic), m.1.max(*system)),
        _ => m,
    });
    println!("max level mic {:.4} system {:.4}; events: {}", peak.0, peak.1, events.len());
    assert!(rec.is_receiving(), "no audio arrived from any device");
    let tracks = rec.stop().unwrap();
    let elapsed = begun.elapsed().as_secs_f64();
    let (m, s) = (seconds(&tracks.mic), seconds(&tracks.system));
    println!("mic {m:.3} s, system {s:.3} s, duration {:.3} s", tracks.duration);
    assert!((m - s).abs() < 0.05 && m > 4.7 && m < elapsed + 0.1, "{m} {s} of {elapsed}");
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
#[ignore = "needs a microphone and a playback device"]
fn live_recovers_after_the_writer_is_killed() {
    let out = folder("live2");
    let rec = Recording::start_with(&out, Options { fake_audio: None, ..Options::default() }).unwrap();
    wait(6500); // past one header flush, so the header is stale by about a second when "killed"
    rec.crash_for_test();
    let tracks = recover(&out).unwrap();
    let (m, s) = (seconds(&tracks.mic), seconds(&tracks.system));
    println!("recovered: mic {m:.3} s, system {s:.3} s");
    assert!(m > 5.5 && (m - s).abs() < 1e-6, "{m} {s}");
    let _ = std::fs::remove_dir_all(&out);
}
