//! Core Audio on the Mac: asking its objects (devices, and the programs that use them), and a tap on everything the Mac
//! plays. cpal does the recording itself; what it does not know about is here.

use anyhow::{Result, bail};
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_core_audio::*;
use objc2_core_foundation::{CFDictionary, CFRetained, CFString};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};
use std::ffi::{CStr, c_void};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU32, Ordering};

const SYSTEM: AudioObjectID = kAudioObjectSystemObject as AudioObjectID;

fn address(selector: AudioObjectPropertySelector, scope: AudioObjectPropertyScope) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress { mSelector: selector, mScope: scope, mElement: kAudioObjectPropertyElementMain }
}

/// One property of a fixed size. `T` has to be the type Core Audio documents for it.
unsafe fn read<T: Copy + Default>(object: AudioObjectID, selector: AudioObjectPropertySelector) -> Option<T> {
    let (at, mut value, mut size) = (address(selector, kAudioObjectPropertyScopeGlobal), T::default(), size_of::<T>() as u32);
    // SAFETY: the buffer is as large as `size` says.
    let status = unsafe { AudioObjectGetPropertyData(object, NonNull::from(&at), 0, std::ptr::null(), NonNull::from(&mut size), NonNull::from(&mut value).cast()) };
    (status == 0 && size as usize == size_of::<T>()).then_some(value)
}

/// A property that is a list of objects.
fn objects(object: AudioObjectID, selector: AudioObjectPropertySelector, scope: AudioObjectPropertyScope) -> Vec<AudioObjectID> {
    let (at, mut size) = (address(selector, scope), 0u32);
    // SAFETY: asks for the size only.
    if unsafe { AudioObjectGetPropertyDataSize(object, NonNull::from(&at), 0, std::ptr::null(), NonNull::from(&mut size)) } != 0 || size == 0 {
        return Vec::new();
    }
    let mut list = vec![0 as AudioObjectID; size as usize / size_of::<AudioObjectID>()];
    // SAFETY: the buffer is as large as `size` says; Core Audio writes back how much it filled.
    let status = unsafe { AudioObjectGetPropertyData(object, NonNull::from(&at), 0, std::ptr::null(), NonNull::from(&mut size), NonNull::from(&mut list[0]).cast()) };
    if status != 0 {
        return Vec::new();
    }
    list.truncate(size as usize / size_of::<AudioObjectID>());
    list
}

fn text(object: AudioObjectID, selector: AudioObjectPropertySelector) -> Option<String> {
    let (at, mut value, mut size) = (address(selector, kAudioObjectPropertyScopeGlobal), std::ptr::null_mut::<CFString>(), size_of::<*mut CFString>() as u32);
    // SAFETY: the property is a CFString that belongs to whoever asked for it.
    let status = unsafe { AudioObjectGetPropertyData(object, NonNull::from(&at), 0, std::ptr::null(), NonNull::from(&mut size), NonNull::from(&mut value).cast()) };
    let value = NonNull::new(value).filter(|_| status == 0)?;
    Some(unsafe { CFRetained::from_raw(value) }.to_string())
}

// ---- programs ---------------------------------------------------------------------------------------------------------

/// A program that has to do with sound at the moment.
#[derive(Clone, Debug)]
pub struct Client {
    pub pid: i32,
    /// Its bundle id; empty for a bare program.
    pub bundle: String,
    /// It has a microphone open.
    pub records: bool,
    /// It has a playback open, silent or not.
    pub plays: bool,
    object: AudioObjectID,
}

impl Client {
    /// The names of the devices it uses, microphones or speakers.
    pub fn devices(&self, capture: bool) -> Vec<String> {
        let scope = if capture { kAudioObjectPropertyScopeInput } else { kAudioObjectPropertyScopeOutput };
        objects(self.object, kAudioProcessPropertyDevices, scope).into_iter().filter_map(name_of).collect()
    }
}

/// Every program macOS counts as one that uses sound, this one left out. Needs no permission.
pub fn clients() -> Vec<Client> {
    let us = std::process::id() as i32;
    objects(SYSTEM, kAudioHardwarePropertyProcessObjectList, kAudioObjectPropertyScopeGlobal)
        .into_iter()
        .filter_map(|object| {
            // SAFETY: a pid_t and two UInt32, as documented.
            let pid = unsafe { read::<i32>(object, kAudioProcessPropertyPID) }.filter(|pid| *pid != us)?;
            let on = |selector| unsafe { read::<u32>(object, selector) }.is_some_and(|v| v != 0);
            Some(Client {
                pid,
                bundle: text(object, kAudioProcessPropertyBundleID).unwrap_or_default(),
                records: on(kAudioProcessPropertyIsRunningInput),
                plays: on(kAudioProcessPropertyIsRunningOutput),
                object,
            })
        })
        .collect()
}

/// A program as an object of Core Audio. `None` until it has used sound for the first time.
fn program(pid: i32) -> Option<AudioObjectID> {
    let at = address(kAudioHardwarePropertyTranslatePIDToProcessObject, kAudioObjectPropertyScopeGlobal);
    let (mut object, mut size) = (0 as AudioObjectID, size_of::<AudioObjectID>() as u32);
    // SAFETY: the qualifier is a pid_t, the answer one object.
    let status = unsafe {
        AudioObjectGetPropertyData(SYSTEM, NonNull::from(&at), size_of::<i32>() as u32, (&raw const pid).cast::<c_void>(), NonNull::from(&mut size), NonNull::from(&mut object).cast())
    };
    (status == 0 && object != 0).then_some(object)
}

// ---- devices ----------------------------------------------------------------------------------------------------------

fn name_of(device: AudioObjectID) -> Option<String> {
    text(device, kAudioObjectPropertyName)
}

/// Where the Mac plays now.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub name: String,
    uid: String,
    /// AirPods go over to telephone sound for a call: the same device, another rate.
    rate: u64,
}

pub fn default_output() -> Option<Output> {
    // SAFETY: one object and one Float64, as documented.
    let device = unsafe { read::<AudioObjectID>(SYSTEM, kAudioHardwarePropertyDefaultOutputDevice) }.filter(|d| *d != 0)?;
    let rate = unsafe { read::<f64>(device, kAudioDevicePropertyNominalSampleRate) }.unwrap_or(0.0);
    // For a test the Mac "moves" to whatever stands in this file (development builds), and stays as it is for its user.
    if let Some(name) = std::env::var_os("NOFORGETTI_FAKE_OUTPUT").filter(|_| cfg!(debug_assertions)).and_then(|file| std::fs::read_to_string(file).ok()) {
        return Some(Output { name: name.trim().into(), uid: name, rate: rate as u64 });
    }
    Some(Output { name: name_of(device)?, uid: text(device, kAudioDevicePropertyDeviceUID)?, rate: rate as u64 })
}

// ---- the tap ----------------------------------------------------------------------------------------------------------

/// What every device made by `Tap` is called, so that it is not offered as a microphone.
pub const TAP_NAME: &str = "Noforgetti tap";

/// Everything the Mac plays, on whichever device, without what this app plays itself: a device to record from, there
/// as long as this lives. Without the permission for it macOS says nothing and delivers silence.
pub struct Tap {
    tap: AudioObjectID,
    device: AudioObjectID,
    /// The device's id for `cpal`.
    pub uid: String,
}

/// Long tests on a computer somebody uses hear nothing but the program that plays for them: its process number is in
/// `NOFORGETTI_HEAR_ONLY` (development builds).
fn only_from() -> Option<AudioObjectID> {
    let pid = std::env::var("NOFORGETTI_HEAR_ONLY").ok().filter(|_| cfg!(debug_assertions))?;
    pid.parse().ok().and_then(program)
}

fn status(status: i32, what: &str) -> Result<()> {
    if status != 0 {
        bail!("{what}: {status}");
    }
    Ok(())
}

fn dictionary(entries: &[(&CStr, &AnyObject)]) -> Retained<NSDictionary<NSString, AnyObject>> {
    let keys: Vec<_> = entries.iter().map(|(key, _)| NSString::from_str(&key.to_string_lossy())).collect();
    NSDictionary::from_slices(&keys.iter().map(|k| &**k).collect::<Vec<_>>(), &entries.iter().map(|(_, value)| *value).collect::<Vec<_>>())
}

impl Tap {
    pub fn open() -> Result<Self> {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        // An object that is not one makes the whole call fail, so nothing is left out rather than a zero.
        let us = program(std::process::id() as i32);
        if us.is_none() {
            log::warn!("what this app plays is not left out of the recording");
        }
        let left_out: Vec<Retained<NSNumber>> = us.map(NSNumber::new_u32).into_iter().collect();
        // SAFETY: plain setters on an object made here.
        let what = unsafe {
            let what = match only_from() {
                Some(one) => CATapDescription::initMonoMixdownOfProcesses(CATapDescription::alloc(), &NSArray::from_retained_slice(&[NSNumber::new_u32(one)])),
                None => CATapDescription::initMonoGlobalTapButExcludeProcesses(CATapDescription::alloc(), &NSArray::from_retained_slice(&left_out)),
            };
            what.setName(&NSString::from_str(TAP_NAME));
            what.setPrivate(true);
            // The user goes on hearing the call.
            what.setMuteBehavior(CATapMuteBehavior::Unmuted);
            what
        };
        let mut tap = 0;
        // SAFETY: the out pointer is valid for the call.
        status(unsafe { AudioHardwareCreateProcessTap(Some(&what), &mut tap) }, "tap")?;

        let uid = format!("{TAP_NAME} {} {}", std::process::id(), NUMBER.fetch_add(1, Ordering::Relaxed));
        let (name, yes) = (NSString::from_str(&uid), NSNumber::new_bool(true));
        let tap_uid = unsafe { what.UUID() }.UUIDString();
        let sub = dictionary(&[(kAudioSubTapUIDKey, &tap_uid), (kAudioSubTapDriftCompensationKey, &yes)]);
        let taps = NSArray::from_retained_slice(&[sub]);
        let properties = dictionary(&[
            (kAudioAggregateDeviceNameKey, &name),
            (kAudioAggregateDeviceUIDKey, &name),
            // Seen by this program only, and gone with it.
            (kAudioAggregateDeviceIsPrivateKey, &yes),
            (kAudioAggregateDeviceTapAutoStartKey, &yes),
            (kAudioAggregateDeviceTapListKey, &taps),
        ]);
        let mut device = 0;
        // SAFETY: NSDictionary and CFDictionary are the same thing to the system.
        let made = unsafe { AudioHardwareCreateAggregateDevice(&*Retained::as_ptr(&properties).cast::<CFDictionary>(), NonNull::from(&mut device)) };
        if let Err(e) = status(made, "device for the tap") {
            unsafe { AudioHardwareDestroyProcessTap(tap) };
            return Err(e);
        }
        Ok(Self { tap, device, uid })
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        // SAFETY: both were made in `open` and are given back once.
        unsafe {
            AudioHardwareDestroyAggregateDevice(self.device);
            AudioHardwareDestroyProcessTap(self.tap);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_programs_that_use_sound_can_be_listed() {
        // A computer without any sound device (a build machine) has an empty list, but never a broken one.
        let us = std::process::id() as i32;
        assert!(clients().iter().all(|c| c.pid > 0 && c.pid != us));
    }
}
