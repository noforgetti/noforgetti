//! Windows: what the PC plays is recorded as WASAPI loopback (an input stream on an output device, which
//! cpal does for us). Teams plays calls on the *communications* default device, everything else on the
//! normal default; they are often different (a headset next to the speakers), so both are recorded
//! when no device is chosen by name. cpal only knows the normal default, so the role lookup is done here.

use super::devices::Want;
use windows::Win32::{
    Devices::Properties::DEVPKEY_Device_FriendlyName,
    Foundation::PROPERTYKEY,
    Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eCommunications, eConsole, eRender},
    System::{
        Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, STGM_READ, StructuredStorage::PropVariantClear},
        Variant::VT_LPWSTR,
    },
};

/// The devices behind "the others" for the setting `playback` (empty = the defaults).
pub fn wants(playback: &str) -> Vec<Want> {
    if playback.trim().is_empty() {
        vec![Want::Output(String::new()), Want::CommsOutput]
    } else {
        vec![Want::Output(playback.to_owned())]
    }
}

/// Friendly name of the default capture or render device for the communications role, or the normal one.
pub fn default_name(capture: bool, communications: bool) -> Option<String> {
    // SAFETY: plain COM calls on interfaces that live until the end of this function. COM is started for
    // this thread first; if it already is (in either mode) the call just says so, which we ignore.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let flow = if capture { eCapture } else { eRender };
        let role = if communications { eCommunications } else { eConsole };
        let device = enumerator.GetDefaultAudioEndpoint(flow, role).ok()?;
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let mut value = store.GetValue(&DEVPKEY_Device_FriendlyName as *const _ as *const PROPERTYKEY).ok()?;
        let variant = &value.Anonymous.Anonymous;
        let name = if variant.vt == VT_LPWSTR {
            let ptr = *(&variant.Anonymous as *const _ as *const *const u16);
            let mut len = 0;
            while len < 4096 && *ptr.add(len) != 0 {
                len += 1;
            }
            Some(String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len)))
        } else {
            None
        };
        let _ = PropVariantClear(&mut value);
        name
    }
}
