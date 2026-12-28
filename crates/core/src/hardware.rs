//! What this computer brings: the processor's name, how many threads it runs and its memory. Settings → Info shows
//! it with what that means for transcription and summaries on the computer.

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
}

/// Read once: the registry and the memory query are cheap, but the Info page draws many times a second.
pub fn machine() -> &'static Machine {
    static MACHINE: std::sync::OnceLock<Machine> = std::sync::OnceLock::new();
    MACHINE.get_or_init(|| Machine {
        cpu: cpu_name().unwrap_or_default(),
        threads: std::thread::available_parallelism().map_or(0, |n| n.get()),
        ram_gb: crate::summary::local::ram_gb(),
        arm64: crate::arch::arm64(),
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
    /// 16 GB and 8 threads or more: transcripts come quickly, both local summary models fit.
    Good,
    /// 8 GB and 4 threads or more: everything works, transcripts take longer, the smaller summary model fits.
    Enough,
    /// Below that: recording works, transcripts take long, summaries better through a provider.
    Below,
}

/// Which model for summaries on the computer fits the memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalSummary {
    /// Qwen 3.5 9B (16 GB).
    Large,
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
            r if r >= 16 => LocalSummary::Large,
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
        Machine { cpu: String::new(), threads, ram_gb, arm64: false }
    }

    #[test]
    fn tiers_follow_memory_and_threads() {
        assert_eq!(m(8, 32).fit(), Fit::Good);
        assert_eq!(m(8, 8).fit(), Fit::Enough);
        assert_eq!(m(4, 16).fit(), Fit::Enough);
        assert_eq!(m(2, 16).fit(), Fit::Below);
        assert_eq!(m(8, 4).fit(), Fit::Below);
        assert_eq!(m(8, 0).fit(), Fit::Good, "unknown memory does not count against the computer");
        assert_eq!(m(8, 16).local_summary(), LocalSummary::Large);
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
    fn this_machine_can_be_read() {
        let m = super::machine();
        assert!(m.threads > 0);
        assert!(m.ram_gb > 0);
        assert!(!m.cpu.is_empty(), "no processor name");
    }
}
