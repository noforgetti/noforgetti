//! The calendars the Mac itself keeps: everything its Calendar app shows, so iCloud, Google, Microsoft 365 and whatever
//! else is set up there. The user allows it once, nothing goes online for it, and only appointments are read.

use crate::calendar::{self, Appointment, Invited};
use crate::i18n::t;
use anyhow::{Result, bail};
use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_event_kit::{EKAuthorizationStatus, EKEntityType, EKEvent, EKEventStatus, EKEventStore, EKParticipant, EKParticipantStatus, EKParticipantType};
use objc2_foundation::{NSDate, NSError};
use std::sync::mpsc;

/// Whether the user allows it; `None` while macOS has not asked yet.
pub fn allowed() -> Option<bool> {
    // SAFETY: a question without side effects.
    match unsafe { EKEventStore::authorizationStatusForEntityType(EKEntityType::Event) } {
        EKAuthorizationStatus::NotDetermined => None,
        status => Some(status == EKAuthorizationStatus::FullAccess),
    }
}

/// Lets macOS ask the user and waits for the answer. It asks only once; later on this says what was answered then.
pub fn ask() -> bool {
    let (tx, rx) = mpsc::channel();
    let answered = RcBlock::new(move |yes: Bool, _: *mut NSError| {
        let _ = tx.send(yes.as_bool());
    });
    // SAFETY: the block lives until the answer has come, or for good when nobody ever answers.
    let store = unsafe { EKEventStore::new() };
    unsafe { store.requestFullAccessToEventsWithCompletion(RcBlock::as_ptr(&answered)) };
    let yes = rx.recv().unwrap_or(false);
    log::info!("the calendars of this Mac are {}", if yes { "allowed" } else { "not allowed" });
    yes
}

/// The appointments between two moments (Unix seconds), as `calendar::read` gives those of a file.
pub fn appointments(from: i64, to: i64) -> Result<Vec<Appointment>> {
    if allowed() != Some(true) {
        bail!(t("macOS does not let Noforgetti read the calendar.", "macOS lässt Noforgetti den Kalender nicht lesen."));
    }
    let date = |unix: i64| NSDate::dateWithTimeIntervalSince1970(unix as f64);
    // SAFETY: plain questions to a store of our own; the predicate comes from the store that is asked with it.
    let mut found: Vec<Appointment> = unsafe {
        let store = EKEventStore::new();
        let between = store.predicateForEventsWithStartDate_endDate_calendars(&date(from), &date(to), None);
        store.eventsMatchingPredicate(&between).iter().filter_map(|event| appointment(&event)).collect()
    };
    calendar::in_order(&mut found);
    Ok(found)
}

/// SAFETY: only reads what the event says.
unsafe fn appointment(event: &EKEvent) -> Option<Appointment> {
    unsafe {
        let (start, end) = (event.startDate().timeIntervalSince1970() as i64, event.endDate().timeIntervalSince1970() as i64);
        let title = event.title().to_string();
        let title = title.trim();
        if event.isAllDay() || end <= start || event.status() == EKEventStatus::Canceled || calendar::called_off(title) {
            return None;
        }
        let guests: Vec<Invited> = event.attendees().iter().flat_map(|all| all.iter()).chain(event.organizer()).map(|who| invited(&who)).collect();
        let known = guests.iter().any(|g| g.me);
        let words = |text: Option<objc2::rc::Retained<objc2_foundation::NSString>>| text.map(|t| t.to_string()).unwrap_or_default();
        let link = event.URL().and_then(|url| url.absoluteString());
        let everywhere = [words(event.location()), words(event.notes()), words(link)].join(" ");
        Some(Appointment { title: title.to_string(), start, end, people: calendar::others(guests.into_iter(), known)?, online: calendar::is_online(&everywhere) })
    }
}

/// SAFETY: only reads what the entry says.
unsafe fn invited(who: &EKParticipant) -> Invited {
    unsafe {
        let address = who.URL().absoluteString().map(|url| url.to_string()).unwrap_or_default();
        Invited {
            // "mailto:mia@example.com"; Exchange also has paths of its own here, which name nobody.
            address: address.strip_prefix("mailto:").unwrap_or_default().to_string(),
            called: who.name().map(|name| name.to_string()).unwrap_or_default(),
            me: who.isCurrentUser(),
            declined: who.participantStatus() == EKParticipantStatus::Declined,
            thing: matches!(who.participantType(), EKParticipantType::Room | EKParticipantType::Resource | EKParticipantType::Group),
        }
    }
}
