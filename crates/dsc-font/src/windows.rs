//! The user's font registrations, which Windows loads fonts from at sign-in,
//! and the session's loaded fonts.

use dotfiles_dsc_font::registry::{self, Changes, Value};
use std::io::ErrorKind;
use std::path::Path;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::types::FromRegValue;

const KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Fonts";

/// The key, created if the user has none yet, for a set to write to.
fn open_for_write() -> Result<RegKey, String> {
    RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey_with_flags(KEY, KEY_READ | KEY_WRITE)
        .map(|(key, _)| key)
        .map_err(|error| format!("couldn't open {KEY}: {error}"))
}

/// The user's font registrations that hold a path: none when the user has
/// no key, which a read leaves uncreated.
fn values() -> Result<Vec<Value>, String> {
    let key = match RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(KEY, KEY_READ) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        key => key.map_err(|error| format!("couldn't open {KEY}: {error}"))?,
    };
    Ok(key
        .enum_values()
        .filter_map(Result::ok)
        .filter_map(|(name, value)| {
            String::from_reg_value(&value)
                .ok()
                .map(|data| Value { name, data })
        })
        .collect())
}

fn write(value: &Value) -> Result<(), String> {
    open_for_write()?
        .set_value(&value.name, &value.data)
        .map_err(|error| format!("couldn't register {}: {error}", value.name))
}

fn remove(name: &str) -> Result<(), String> {
    open_for_write()?
        .delete_value(name)
        .map_err(|error| format!("couldn't unregister {name}: {error}"))
}

/// Loads the font at `path` into this session, so programs started from
/// now on can use it before the next sign-in. A font that won't load is
/// still registered, and loads then.
fn load(path: &str) {
    use windows_sys::Win32::Graphics::Gdi::AddFontResourceW;

    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` is NUL-terminated and outlives the call.
    unsafe { AddFontResourceW(wide.as_ptr()) };
}

/// Unloads the font at `path` from this session, as its registration goes.
/// A font the session never loaded is no loss.
fn unload(path: &str) {
    use windows_sys::Win32::Graphics::Gdi::RemoveFontResourceW;

    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` is NUL-terminated and outlives the call.
    unsafe { RemoveFontResourceW(wide.as_ptr()) };
}

/// Tells running programs the fonts changed, waiting on none that hangs.
fn announce() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_FONTCHANGE,
    };

    let mut result = 0usize;
    // SAFETY: a broadcast with no pointers in its parameters; `result`
    // outlives the call.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_FONTCHANGE,
            0,
            0,
            SMTO_ABORTIFHUNG,
            1000,
            &raw mut result,
        )
    };
}

/// What brings the registrations of the fonts in `dir` up to date.
pub fn changes(dir: &Path) -> Result<Changes, String> {
    let shown = dir
        .to_str()
        .ok_or_else(|| format!("{} isn't valid Unicode", dir.display()))?
        .replace('/', "\\");
    let shown = shown.trim_end_matches('\\');
    registry::changes(shown, &dotfiles_dsc_font::files::fonts(dir)?, &values()?)
}

/// Registers what `changes` lists, swaps the session's loaded fonts to
/// match, and tells running programs, even when a step fails partway, since
/// the steps before it already changed the session.
pub fn register(changes: &Changes) -> Result<(), String> {
    if changes.is_empty() {
        return Ok(());
    }
    for path in &changes.unload {
        unload(path);
    }
    let applied = changes
        .write
        .iter()
        .try_for_each(|value| {
            write(value)?;
            load(&value.data);
            Ok(())
        })
        .and_then(|()| changes.remove.iter().try_for_each(|name| remove(name)));
    announce();
    applied
}
