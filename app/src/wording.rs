//! The words that name the machine. The catalog and the pages say "phone",
//! as Denial writes them; on a PC, each of those is said as `PC` has it, in
//! titles, rows, dialogs and search alike.

#[cfg(test)]
use std::cell::Cell;
#[cfg(not(test))]
use std::sync::atomic::{AtomicBool, Ordering};

use denial_look::words;
use denial_look_gpui::Icon;
use gpui::SharedString;

use crate::catalog::Page;

#[cfg(not(test))]
static ON_PC: AtomicBool = AtomicBool::new(false);
// Tests of a phone's window and a PC's run side by side.
#[cfg(test)]
thread_local!(static ON_PC: Cell<bool> = const { Cell::new(false) });

/// Says from now on what a PC is told, or a phone.
pub fn set_pc(pc: bool) {
    #[cfg(not(test))]
    ON_PC.store(pc, Ordering::Relaxed);
    #[cfg(test)]
    ON_PC.set(pc);
}

fn on_pc() -> bool {
    #[cfg(not(test))]
    return ON_PC.load(Ordering::Relaxed);
    #[cfg(test)]
    return ON_PC.get();
}

/// What a phone is told, and what a PC is told instead.
pub const PC: &[(&str, &str)] = &[
    ("About phone", "About PC"),
    ("This phone", "This PC"),
    ("Phone name", "PC name"),
    ("Phone number", "SIM number"),
    (
        "Could not rename the phone: {why}",
        "Could not rename the PC: {why}",
    ),
    ("Sound and vibration", "Sound"),
    ("Volume, ringtone, vibration", "Volume and sounds"),
    ("No popups, sounds or vibration", "No popups or sounds"),
    (
        "Phones use the lock delay after the display turns off.",
        "Locks the session after a while without use",
    ),
    (
        "Share this phone's connection",
        "Share this PC's connection",
    ),
    (
        "UPower, which reads the battery, does not run on this phone",
        "UPower, which reads the battery, does not run on this PC",
    ),
    (
        "The charger runs the phone, and the battery keeps its charge.",
        "The charger runs the PC, and the battery keeps its charge.",
    ),
    (
        "dmail, the modem service, does not run on this phone",
        "dmail, the modem service, does not run on this PC",
    ),
    (
        "It needs its PUK, which the phone cannot take yet",
        "It needs its PUK, which Settings cannot take yet",
    ),
    (
        "When the phone is on a network",
        "When the PC is on a network",
    ),
    (
        "Calls and data stop for a few seconds while the phone registers again",
        "Calls and data stop for a few seconds while the PC registers again",
    ),
    (
        "BlueZ does not run on this phone",
        "BlueZ does not run on this PC",
    ),
    (
        "The phone unpairs it. Pairing again needs it in pairing mode.",
        "The PC unpairs it. Pairing again needs it in pairing mode.",
    ),
    (
        "The device offers nothing the phone can use",
        "The device offers nothing the PC can use",
    ),
    (
        "Neither NetworkManager nor iwd runs on this phone",
        "Neither NetworkManager nor iwd runs on this PC",
    ),
    ("Phone's default", "PC's default"),
    (
        "The phone stops joining it, and its password is deleted.",
        "The PC stops joining it, and its password is deleted.",
    ),
    ("The phone stops joining it.", "The PC stops joining it."),
    (
        "The phone has no service to set the time",
        "The PC has no service to set the time",
    ),
    (
        "It no longer unlocks the phone.",
        "It no longer unlocks the PC.",
    ),
];

fn instead(text: &str) -> Option<&'static str> {
    if !on_pc() {
        return None;
    }
    PC.iter()
        .find(|(phone, _)| *phone == text)
        .map(|&(_, pc)| pc)
}

/// `text` as this machine is told it, in English.
pub fn here(text: &str) -> &str {
    instead(text).unwrap_or(text)
}

/// `denial_look::words::tr`, as this machine is told it.
pub fn tr(english: &'static str) -> &'static str {
    words::tr(instead(english).unwrap_or(english))
}

/// `denial_look::words::fill`, as this machine is told it.
pub fn fill(english: &'static str, values: &[(&str, &str)]) -> String {
    words::fill(instead(english).unwrap_or(english), values)
}

/// `denial_look_gpui::say`, as this machine is told it.
pub fn say(text: impl Into<SharedString>) -> SharedString {
    let text = text.into();
    match instead(&text) {
        Some(pc) => denial_look_gpui::say(pc),
        None => denial_look_gpui::say(text),
    }
}

/// What this machine looks like.
pub fn machine() -> Icon {
    if on_pc() { Icon::Computer } else { Icon::Phone }
}

/// The icon of `page`: About's is a phone on a phone and a computer on a PC.
pub fn page_icon(page: &Page) -> Icon {
    match page.icon {
        Icon::Device if on_pc() => Icon::Computer,
        icon => icon,
    }
}

/// Whether `text` calls the machine a phone; a microphone is no phone.
#[cfg(test)]
pub fn names_a_phone(text: &str) -> bool {
    text.to_lowercase()
        .replace("microphone", "")
        .contains("phone")
}

#[cfg(test)]
mod tests {
    use super::{PC, names_a_phone};

    #[test]
    fn a_pc_is_never_called_a_phone() {
        let chinese = |text: &str| {
            let mut words = crate::words::CHINESE.iter();
            words
                .find(|(english, _)| *english == text)
                .map(|&(_, said)| said)
        };
        for (phone, pc) in PC {
            assert!(!names_a_phone(pc), "{pc}");
            assert!(chinese(phone).is_some(), "{phone:?} is said nowhere");
            let said = chinese(pc).unwrap_or_else(|| panic!("{pc:?} has no Chinese"));
            assert!(!said.contains("手机"), "{said}");
        }
    }

    /// What the catalog says of a phone is in the table, or is on a phone
    /// alone.
    #[test]
    fn the_catalog_has_its_words_for_a_pc() {
        const PHONE_ONLY: &[&str] = &["style.shade", "language.resize", "apps.phone"];
        let known = |text: &str| !names_a_phone(text) || PC.iter().any(|(phone, _)| *phone == text);
        for page in crate::catalog::GROUPS.iter().flat_map(|group| group.pages) {
            assert!(known(page.title) && known(page.summary), "{}", page.id);
        }
        for (page, _, item) in crate::catalog::items() {
            // The monitor beside a phone.
            if page.id == "monitor" || PHONE_ONLY.contains(&item.key) {
                continue;
            }
            assert!(
                known(item.title) && item.detail.is_none_or(known),
                "{}",
                item.key
            );
        }
    }
}
