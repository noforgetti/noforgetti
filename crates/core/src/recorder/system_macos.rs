//! macOS: what the Mac plays, as the second track. One tap takes everything on whichever device it is played, so there
//! is nothing to choose and nothing to follow; only when the Mac goes over to another device the tap is made anew.

use super::devices::Want;
use crate::coreaudio;
use crate::detect::apps;

/// The chosen playback device means nothing here: the tap hears all of them.
pub fn wants(_playback: &str) -> Vec<Want> {
    vec![Want::Everything]
}

/// Roles do not exist outside Windows: the plain default is used.
pub fn default_name(_capture: bool, _communications: bool) -> Option<String> {
    None
}

/// The microphones the call apps use now.
pub fn used_by_calls(capture: bool) -> Vec<String> {
    let mut names = Vec::new();
    for client in coreaudio::clients().into_iter().filter(|c| capture && c.records) {
        let app = crate::mac::app_of(client.pid, &client.bundle);
        if apps::for_process(&app).is_some() || apps::is_browser(&apps::app_id(&app)) {
            for name in client.devices(capture).into_iter().filter(|name| !is_made_up(name)) {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    }
    names
}

/// Devices that are no microphone of their own: our tap, what call apps set up to share a computer's sound, and what macOS
/// puts together for one program (its default devices, or a microphone with echo cancellation).
pub fn is_made_up(name: &str) -> bool {
    name.starts_with(coreaudio::TAP_NAME) || ["Microsoft Teams Audio", "ZoomAudioDevice"].iter().any(|n| name.contains(n)) || ["CADefaultDeviceAggregate", "VPAUAggregate"].iter().any(|n| name.starts_with(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_microphones_count() {
        for (name, made_up) in [("MacBook Pro-Mikrofon", false), ("AirPods Pro", false), ("VPAUAggregateAudioDevice-0x10f8040a0", true), ("CADefaultDeviceAggregate-4711-0", true), ("Noforgetti tap 1 0", true)] {
            assert_eq!(is_made_up(name), made_up, "{name}");
        }
    }
}
