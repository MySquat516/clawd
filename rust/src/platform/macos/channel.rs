//! Der Weg zum laufenden Clawd: Mitteilungen zwischen Programmen (`NSDistributedNotificationCenter`), mit
//! demselben Namen und Inhalt wie in der Swift-App. So verstehen sich alte und neue Fassung: Stehen noch die
//! Einträge der alten in Claude Codes Einstellungen, denkt die neue trotzdem schon mit.
//! Ein zweiter Start schickt den laufenden Clawds „call“: alle zum Mauszeiger.

use crate::app::message::Message;
use crate::core::claude::ClaudeEvent;
use objc2::runtime::{AnyObject, Sel};
use objc2_foundation::{
    NSDictionary, NSDistributedNotificationCenter, NSNotification, NSNotificationSuspensionBehavior, NSString,
};

const CLAUDE: &str = "local.clawd.desktop-buddy.claude";
const CALL: &str = "local.clawd.desktop-buddy.call";

/// Schickt `message` an alle Clawds dieser Anmeldung; ohne einen verhallt es.
pub fn send(message: &Message) {
    let (name, fields) = match message {
        Message::Claude(event) => (CLAUDE, event.fields()),
        Message::Call => (CALL, Vec::new()),
    };
    let texts: Vec<_> = fields.iter().map(|(k, v)| (NSString::from_str(k), NSString::from_str(v))).collect();
    let (keys, values): (Vec<&NSString>, Vec<&NSString>) = texts.iter().map(|(k, v)| (&**k, &**v)).unzip();
    let info = NSDictionary::from_slices(&keys, &values);
    // SAFETY: Schlüssel und Werte sind Text, wie es Mitteilungen zwischen Programmen verlangen.
    unsafe {
        NSDistributedNotificationCenter::defaultCenter().postNotificationName_object_userInfo_deliverImmediately(
            &NSString::from_str(name),
            None,
            Some(info.cast_unchecked()),
            true,
        );
    }
}

/// Ab jetzt ruft jede Nachricht `method` an `observer` auf.
///
/// # Safety
/// `method` nimmt genau eine `NSNotification`.
pub unsafe fn listen(observer: &AnyObject, method: Sel) {
    let center = NSDistributedNotificationCenter::defaultCenter();
    for name in [CLAUDE, CALL] {
        // Clawd ist nie das aktive Programm: auch „im Hintergrund“ gleich zustellen.
        unsafe {
            center.addObserver_selector_name_object_suspensionBehavior(
                observer,
                method,
                Some(&NSString::from_str(name)),
                None,
                NSNotificationSuspensionBehavior::DeliverImmediately,
            );
        }
    }
}

/// Was in einer Mitteilung steht; Fremdes und Unverständliches ist `None`.
pub fn message(note: &NSNotification) -> Option<Message> {
    if note.name().to_string() == CALL {
        return Some(Message::Call);
    }
    let info = note.userInfo()?;
    let text = |key: &str| {
        let value = info.objectForKey(&NSString::from_str(key))?;
        Some(value.downcast_ref::<NSString>()?.to_string())
    };
    ClaudeEvent::from_fields(text).map(Message::Claude)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::claude::EventKind;

    fn note(name: &str, pairs: &[(&str, &str)]) -> objc2::rc::Retained<NSNotification> {
        let texts: Vec<_> = pairs.iter().map(|(k, v)| (NSString::from_str(k), NSString::from_str(v))).collect();
        let (keys, values): (Vec<&NSString>, Vec<&NSString>) = texts.iter().map(|(k, v)| (&**k, &**v)).unzip();
        let info = NSDictionary::from_slices(&keys, &values);
        let name = NSString::from_str(name);
        unsafe { NSNotification::notificationWithName_object_userInfo(&name, None, Some(info.cast_unchecked())) }
    }

    #[test]
    fn messages_like_the_swift_app() {
        let read = note(CLAUDE, &[("kind", "toolStart"), ("session", "s1"), ("tool", "Read")]);
        let event = ClaudeEvent::new(EventKind::ToolStart, "s1", Some("Read"));
        assert_eq!(message(&read), Some(Message::Claude(event)));
        assert_eq!(message(&note(CLAUDE, &[("kind", "fliegen"), ("session", "s1")])), None);
        assert_eq!(message(&note(CLAUDE, &[])), None);
        assert_eq!(message(&note(CALL, &[])), Some(Message::Call));
    }
}
