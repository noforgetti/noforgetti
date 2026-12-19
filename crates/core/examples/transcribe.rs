//! `cargo run --release -p noforgetti-core --example transcribe -- <16 kHz mono wav>`: prints the timed segments.
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let wav = std::env::args().nth(1).expect("usage: transcribe <wav>");
    let t = Instant::now();
    let tr = noforgetti_core::transcribe::Transcriber::load(&noforgetti_core::models_dir())?;
    println!("model loaded in {:.1}s", t.elapsed().as_secs_f32());
    let t = Instant::now();
    for s in tr.transcribe(std::path::Path::new(&wav))? {
        println!("[{:6.2}-{:6.2}] {}", s.start, s.end, s.text);
    }
    println!("transcribed in {:.1}s", t.elapsed().as_secs_f32());
    Ok(())
}
