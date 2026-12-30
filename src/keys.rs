//! Use physical XKB names on desktop keyboards for layout-independent
//! shortcuts. Virtual keyboards can assign arbitrary numbers to their keys,
//! so fall back to their declared symbols instead of assuming evdev codes.
use std::{fs::File, io::Read, os::fd::OwnedFd};
use xkbcommon::xkb::{self, Keysym as K};

pub fn read_map(fd: OwnedFd, len: u32) -> Option<xkb::Keymap> {
    if len == 0 || len > 4 * 1024 * 1024 {
        return None;
    }
    let mut text = String::new();
    File::from(fd)
        .take(len as u64)
        .read_to_string(&mut text)
        .ok()?;
    if text.ends_with('\0') {
        text.pop();
    }
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    xkb::Keymap::new_from_string(
        &context,
        text,
        xkb::KEYMAP_FORMAT_TEXT_V1,
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
}

pub fn symbol(map: &xkb::Keymap, key: u32) -> Option<K> {
    // The XKB numbering of the first physical key starts at 8 on Wayland.
    let key = xkb::Keycode::new(key.checked_add(8)?);
    let symbol = match map.key_get_name(key)? {
        "AE01" => K::_1,
        "AE02" => K::_2,
        "AE03" => K::_3,
        "AE04" => K::_4,
        "AE11" => K::minus,
        "AE12" => K::equal,
        "AD01" => K::q,
        "AD02" => K::w,
        "AD10" => K::p,
        _ => *map.key_get_syms_by_level(key, 0, 0).first()?,
    };
    Some(symbol)
}
