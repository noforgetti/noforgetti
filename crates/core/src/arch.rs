//! The machine's architecture, not the build's. The x64 build also runs emulated on Windows on ARM; then
//! the separate llama.cpp server and updates should still be the ARM64 versions, and reports should say so.

/// Whether the computer itself is ARM64.
pub fn arm64() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::IMAGE_FILE_MACHINE_ARM64;
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};
        let (mut process, mut native) = (0, 0);
        // SAFETY: the pseudo handle of the own process and two out values on the stack.
        let ok = unsafe { IsWow64Process2(GetCurrentProcess(), &mut process, &mut native) } != 0;
        if ok {
            return native == IMAGE_FILE_MACHINE_ARM64;
        }
    }
    cfg!(target_arch = "aarch64")
}

/// The x64 build running on an ARM64 computer.
pub fn emulated() -> bool {
    arm64() && !cfg!(target_arch = "aarch64")
}

#[cfg(test)]
mod tests {
    #[test]
    fn this_machine_is_consistent() {
        // On the x64 CI and dev machines this is false; on the windows-11-arm runner the native build says true.
        assert_eq!(super::arm64(), cfg!(target_arch = "aarch64") || super::emulated());
    }
}
