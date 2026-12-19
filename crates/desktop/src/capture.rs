//! "In Bildschirmfreigaben verbergen" (App-UX "Anrufkarte", Sonderfälle): keeps the card and the pill out of
//! screen sharing and screen recordings, when the user switched that on. It is off by default: a visible
//! recording indicator is the honest one.

/// Windows: `SetWindowDisplayAffinity` with `WDA_EXCLUDEFROMCAPTURE` (Windows 10 version 2004 and later; on
/// older ones the call fails and the window stays visible, which is the safe side for an indicator).
#[cfg(windows)]
pub fn exclude(window: &gpui_kit::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE};
    if let Ok(handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Win32(h) = handle.as_raw()
    {
        // Safety: the handle belongs to the window being opened, which is alive for this call.
        let ok = unsafe { SetWindowDisplayAffinity(h.hwnd.get() as _, WDA_EXCLUDEFROMCAPTURE) };
        if ok == 0 {
            log::warn!("the card could not be hidden from screen sharing");
        }
    }
}

/// macOS: `NSWindow.sharingType = .none`. The Mac side adds it (it has to be tried on a real Mac).
#[cfg(not(windows))]
pub fn exclude(_window: &gpui_kit::Window) {}
