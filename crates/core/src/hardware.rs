//! What this computer brings: the processor's name, how many threads it runs, its memory and its graphics chip. The choice
//! of the speech model goes by it (`models::recommended`), and Settings → Info shows it with what that means for
//! transcription and summaries on the computer.

/// The computer as the app sees it.
#[derive(Clone, Debug)]
pub struct Machine {
    /// "Intel(R) Core(TM) Ultra 7 155H" as the system names it; empty when it cannot be read.
    pub cpu: String,
    /// Logical processors (threads).
    pub threads: usize,
    /// Physical memory in GB, rounded; 0 when it cannot be read.
    pub ram_gb: u64,
    pub arm64: bool,
    pub graphics: Graphics,
}

/// What the graphics chip is good for, for the models that work on it (`llama`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Graphics {
    /// None, or none that llama.cpp could use: the processor does it all.
    #[default]
    None,
    /// One that is old or small: only the small models.
    Modest,
    /// The large speech model of 2 GB takes a fraction of the call's time.
    Strong,
    /// It has room for the large summary model as well, which takes 7 GB with what it works with.
    Roomy,
}

/// Read once: the registry and the memory query are cheap, but the Info page draws many times a second.
pub fn machine() -> &'static Machine {
    static MACHINE: std::sync::OnceLock<Machine> = std::sync::OnceLock::new();
    MACHINE.get_or_init(|| Machine {
        cpu: cpu_name().unwrap_or_default(),
        threads: std::thread::available_parallelism().map_or(0, |n| n.get()),
        ram_gb: crate::summary::local::ram_gb(),
        arm64: crate::arch::arm64(),
        graphics: graphics(),
    })
}

/// Seconds that go on while the computer sleeps. `Instant` does that on Windows; on the Mac it stands still, and a night
/// with the lid closed would look like no time at all.
pub fn since_boot() -> f64 {
    #[cfg(target_os = "macos")]
    {
        let mut now = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: the structure outlives the call.
        unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC_RAW, &mut now) };
        now.tv_sec as f64 + now.tv_nsec as f64 / 1e9
    }
    #[cfg(not(target_os = "macos"))]
    {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
    }
}

/// How well the computer suits Noforgetti, from tiers measured on real laptops in December 2026.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// 16 GB and 8 threads or more: transcripts come quickly, the memory is enough for both local summary models.
    Good,
    /// 8 GB and 4 threads or more: everything works, transcripts take longer, the smaller summary model fits.
    Enough,
    /// Below that: recording works, transcripts take long, summaries better through a provider.
    Below,
}

/// Which model for summaries on the computer suits it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalSummary {
    /// Qwen 3.5 9B (16 GB, and a graphics chip that has room for it).
    Large,
    /// The memory is enough for it, but without such a chip it takes much longer. So Qwen 3.5 4B.
    LargeIsSlow,
    /// Qwen 3.5 4B (8 GB).
    Small,
    None,
}

impl Machine {
    pub fn fit(&self) -> Fit {
        // Memory that cannot be read does not count against the computer.
        let ram = if self.ram_gb == 0 { 16 } else { self.ram_gb };
        if ram >= 16 && self.threads >= 8 {
            Fit::Good
        } else if ram >= 8 && self.threads >= 4 {
            Fit::Enough
        } else {
            Fit::Below
        }
    }

    pub fn local_summary(&self) -> LocalSummary {
        match self.ram_gb {
            0 => LocalSummary::Small,
            r if r >= 16 && self.graphics == Graphics::Roomy => LocalSummary::Large,
            r if r >= 16 => LocalSummary::LargeIsSlow,
            r if r >= 8 => LocalSummary::Small,
            _ => LocalSummary::None,
        }
    }

    /// Minutes one hour of call takes with the default model, speakers included, as a range. Transcription runs
    /// on half the threads (`transcribe::threads`); on a Core Ultra 7 258V whole calls took 0.12 to 0.22 of their
    /// length with all 8 processors, 0.35 with 4 and 0.99 with 2. Older processors are slower: the upper end allows
    /// twice the time.
    pub fn hour_minutes(&self) -> (u32, u32) {
        let used = (self.threads / 2).max(1) as f64;
        let factor = (0.5 / used).clamp(0.12, 0.5);
        let low = (60.0 * factor).round() as u32;
        (low, low * 2)
    }
}

/// Whether the computer runs on power from the socket; one without a battery does.
#[cfg(windows)]
pub fn on_mains() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    // 0 means on battery, 255 unknown.
    unsafe { GetSystemPowerStatus(&mut status) == 0 || status.ACLineStatus != 0 }
}

/// Memory nothing uses at the moment, in GB.
#[cfg(windows)]
pub fn free_ram_gb() -> Option<f64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then(|| status.ullAvailPhys as f64 / 1e9)
}

/// The app only waits from here on: the memory it does not touch goes to the other programs. What is needed again comes
/// back by itself.
pub fn rest() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        // Safety: a plain call on this process; a refusal changes nothing.
        unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
    }
}

/// This thread only gets what every other program leaves over.
#[cfg(windows)]
pub fn behind_everything() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST};
    // Safety: a plain call on this thread; a refusal changes nothing.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST) };
}

#[cfg(target_os = "macos")]
pub fn on_mains() -> bool {
    crate::mac::on_mains()
}

#[cfg(target_os = "macos")]
pub fn free_ram_gb() -> Option<f64> {
    crate::mac::free_memory().map(|bytes| bytes as f64 / 1e9)
}

#[cfg(target_os = "macos")]
pub fn behind_everything() {
    crate::mac::give_way();
}

// Not measured on other systems yet: without a figure for the free memory nothing is done ahead there.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn on_mains() -> bool {
    true
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn free_ram_gb() -> Option<f64> {
    None
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn behind_everything() {}

/// Every Mac with Apple silicon has a chip that is up to it.
#[cfg(not(windows))]
fn graphics() -> Graphics {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) { Graphics::Roomy } else { Graphics::None }
}

/// The best of the graphics chips. Asked of Windows, which knows them without loading a driver into this program: one of
/// those that is broken must not end it.
#[cfg(windows)]
fn graphics() -> Graphics {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};
    // llama.cpp works through Vulkan, which comes with the driver of the maker.
    if !crate::paths::system32("vulkan-1.dll").is_file() {
        return Graphics::None;
    }
    // Safety: plain calls, and what they fill in is read only if they succeed.
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return Graphics::None };
    (0..)
        .map_while(|i| unsafe { factory.EnumAdapters1(i) }.ok())
        .filter_map(|adapter| unsafe { adapter.GetDesc1() }.ok())
        .filter(|chip| chip.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0)
        .map(|chip| {
            let name = String::from_utf16_lossy(&chip.Description);
            let name = name.trim_end_matches('\0');
            let found = class(chip.VendorId, name, chip.DedicatedVideoMemory as u64);
            log::info!("graphics chip: {name}, {:.1} GB of its own: {found:?}", chip.DedicatedVideoMemory as f64 / 1e9);
            (chip.VendorId, found)
        })
        .reduce(used)
        .map_or(Graphics::None, |(_, found)| found)
}

#[cfg(any(windows, test))]
const NVIDIA: u32 = 0x10DE;

/// Which of two chips llama.cpp works on. A card of its own beats the chip in the processor, also where it is the weaker one.
#[cfg(any(windows, test))]
fn used(one: (u32, Graphics), two: (u32, Graphics)) -> (u32, Graphics) {
    match (one.0 == NVIDIA, two.0 == NVIDIA) {
        (true, false) => one,
        (false, true) => two,
        _ if two.1 > one.1 => two,
        _ => one,
    }
}

/// By maker, name and memory of its own in bytes. The names are the ones Windows shows: "NVIDIA GeForce RTX 4060 Laptop GPU",
/// "AMD Radeon(TM) 780M", "Intel(R) Arc(TM) 140V GPU (16GB)", "Intel(R) UHD Graphics 620".
#[cfg(any(windows, test))]
fn class(maker: u32, name: &str, own: u64) -> Graphics {
    const AMD: u32 = 0x1002;
    const INTEL: u32 = 0x8086;
    let name = name.to_ascii_lowercase();
    // A model and what it works with; cards are sold with 4 and 8 GB and report a little less.
    let (enough, roomy) = (own > 3_500_000_000, own > 7_500_000_000);
    match maker {
        NVIDIA | AMD if roomy => Graphics::Roomy,
        // Part of the processor, with the computer's memory: "680M", "780M", "8060S" and what came after them.
        AMD if name.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w.len() >= 4 && w.ends_with(['m', 's']) && w[..w.len() - 1].parse::<u32>().is_ok_and(|n| n >= 600)) => Graphics::Roomy,
        NVIDIA | AMD if enough => Graphics::Strong,
        // The one in the processor has next to nothing of its own and takes what it needs from the computer.
        INTEL if name.contains("arc") => if roomy || own < 1_500_000_000 { Graphics::Roomy } else { Graphics::Strong },
        NVIDIA | AMD | INTEL => Graphics::Modest,
        // Virtual ones, and Qualcomm's (`llama::leaves_graphics_alone`).
        _ => Graphics::None,
    }
}

/// The processor's name as people say it: "Intel Core Ultra 7 258V", without the trademark signs, the trailing
/// "CPU @ 2.80GHz" and the doubled blanks some systems pad it with.
fn cpu_name() -> Option<String> {
    tidy(&raw_cpu_name()?)
}

fn tidy(raw: &str) -> Option<String> {
    let clean = raw.replace("(R)", "").replace("(r)", "").replace("(TM)", "").replace("(tm)", "");
    let clean = clean.split(" @ ").next().unwrap_or("");
    let words: Vec<&str> = clean.split_whitespace().filter(|w| !w.eq_ignore_ascii_case("CPU") && !w.eq_ignore_ascii_case("Processor")).collect();
    (!words.is_empty()).then(|| words.join(" "))
}

#[cfg(windows)]
fn raw_cpu_name() -> Option<String> {
    winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
        .and_then(|k| k.get_value::<String, _>("ProcessorNameString"))
        .ok()
}

#[cfg(target_os = "macos")]
fn raw_cpu_name() -> Option<String> {
    let out = std::process::Command::new("sysctl").args(["-n", "machdep.cpu.brand_string"]).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn raw_cpu_name() -> Option<String> {
    let info = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    info.lines().find_map(|l| l.strip_prefix("model name")).and_then(|l| l.split_once(':')).map(|(_, v)| v.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fails on a Mac that has slept since it was started, if the clock stands still meanwhile.
    #[test]
    fn the_clock_goes_on_while_the_computer_sleeps() {
        let before = since_boot();
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!((0.05..5.0).contains(&(since_boot() - before)), "{}", since_boot() - before);
        #[cfg(target_os = "macos")]
        {
            let boot = |clock| {
                let mut size = size_of::<libc::timeval>();
                let mut at = libc::timeval { tv_sec: 0, tv_usec: 0 };
                // SAFETY: the structure is what this name answers with, and as large as said.
                assert_eq!(unsafe { libc::sysctlbyname(clock, (&raw mut at).cast(), &mut size, std::ptr::null_mut(), 0) }, 0);
                at.tv_sec as f64
            };
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
            let up = now - boot(c"kern.boottime".as_ptr());
            assert!((since_boot() - up).abs() < 120.0, "{} and {up}", since_boot());
        }
    }

    fn m(threads: usize, ram_gb: u64) -> Machine {
        Machine { cpu: String::new(), threads, ram_gb, arm64: false, graphics: Graphics::None }
    }

    #[test]
    fn tiers_follow_memory_and_threads() {
        assert_eq!(m(8, 32).fit(), Fit::Good);
        assert_eq!(m(8, 8).fit(), Fit::Enough);
        assert_eq!(m(4, 16).fit(), Fit::Enough);
        assert_eq!(m(2, 16).fit(), Fit::Below);
        assert_eq!(m(8, 4).fit(), Fit::Below);
        assert_eq!(m(8, 0).fit(), Fit::Good, "unknown memory does not count against the computer");
        assert_eq!(m(8, 16).local_summary(), LocalSummary::LargeIsSlow);
        assert_eq!(Machine { graphics: Graphics::Strong, ..m(8, 16) }.local_summary(), LocalSummary::LargeIsSlow, "a card of 4 GB has no room for it");
        assert_eq!(Machine { graphics: Graphics::Roomy, ..m(8, 16) }.local_summary(), LocalSummary::Large);
        assert_eq!(Machine { graphics: Graphics::Roomy, ..m(8, 8) }.local_summary(), LocalSummary::Small);
        assert_eq!(m(8, 12).local_summary(), LocalSummary::Small);
        assert_eq!(m(8, 4).local_summary(), LocalSummary::None);
    }

    #[test]
    fn an_hour_takes_less_with_more_threads() {
        assert_eq!(m(8, 32).hour_minutes(), (8, 16), "the measured laptop took 7 to 10 minutes");
        assert_eq!(m(4, 8).hour_minutes(), (15, 30));
        assert_eq!(m(2, 8).hour_minutes(), (30, 60));
        assert_eq!(m(32, 64).hour_minutes(), (7, 14), "no faster than the measured speed allows");
    }

    #[test]
    fn processor_names_read_like_people_say_them() {
        assert_eq!(tidy("Intel(R) Core(TM) Ultra 7 258V").as_deref(), Some("Intel Core Ultra 7 258V"));
        assert_eq!(tidy("Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz").as_deref(), Some("Intel Core i5-8250U"));
        assert_eq!(tidy("AMD Ryzen 7 7840U w/ Radeon 780M Graphics      ").as_deref(), Some("AMD Ryzen 7 7840U w/ Radeon 780M Graphics"));
        assert_eq!(tidy("Snapdragon(R) X Elite - X1E78100 - Qualcomm(R) Oryon(TM) CPU").as_deref(), Some("Snapdragon X Elite - X1E78100 - Qualcomm Oryon"));
        assert_eq!(tidy("   "), None);
    }

    #[test]
    fn a_graphics_chip_is_judged_by_its_name_and_memory() {
        const GB: u64 = 1 << 30;
        for (maker, name, own, class_) in [
            (0x10DE, "NVIDIA GeForce RTX 4060 Laptop GPU", 8 * GB - 200_000_000, Graphics::Roomy),
            (0x10DE, "NVIDIA GeForce RTX 4050 Laptop GPU", 6 * GB - 200_000_000, Graphics::Strong),
            (0x10DE, "NVIDIA GeForce GTX 1650", 4 * GB - 170_000_000, Graphics::Strong),
            (0x10DE, "NVIDIA GeForce MX150", 2 * GB, Graphics::Modest),
            (0x1002, "AMD Radeon RX 7600", 8 * GB, Graphics::Roomy),
            (0x1002, "AMD Radeon(TM) 780M", GB / 2, Graphics::Roomy),
            (0x1002, "AMD Radeon 890M Graphics", 4 * GB, Graphics::Roomy),
            (0x1002, "AMD Radeon(TM) Graphics", GB / 2, Graphics::Modest),
            (0x1002, "AMD Radeon(TM) Vega 8 Graphics", 2 * GB, Graphics::Modest),
            (0x8086, "Intel(R) Arc(TM) 140V GPU (16GB)", GB / 8, Graphics::Roomy),
            (0x8086, "Intel(R) Arc(TM) A380 Graphics", 6 * GB, Graphics::Strong),
            (0x8086, "Intel(R) Iris(R) Xe Graphics", GB / 8, Graphics::Modest),
            (0x8086, "Intel(R) UHD Graphics 620", GB / 8, Graphics::Modest),
            (0x4D4F_4351, "Qualcomm(R) Adreno(TM) X1-85 GPU", 0, Graphics::None),
            (0x1414, "Microsoft Basic Render Driver", 0, Graphics::None),
        ] {
            assert_eq!(class(maker, name, own), class_, "{name}");
        }
        let (small, good) = ((NVIDIA, Graphics::Modest), (0x1002, Graphics::Strong));
        assert_eq!((used(small, good), used(good, small)), (small, small), "llama.cpp takes the card");
        assert_eq!(used((0x8086, Graphics::Modest), good), good);
    }

    #[test]
    fn this_machine_can_be_read() {
        let m = super::machine();
        assert!(m.threads > 0);
        assert!(m.ram_gb > 0);
        assert!(!m.cpu.is_empty(), "no processor name");
    }
}
