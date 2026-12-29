//! The user's settings, kept as JSON in the registry.

use crate::win::wide;
use serde::{Deserialize, Serialize};
use std::ptr::{null, null_mut};
use windows_sys::Win32::System::Registry::*;

pub const KEY: &str = r"SOFTWARE\CodeGator\RandomScreenSaver";
const VALUE: &str = "AppOptions";
/// The saver last shown in the little preview box, for the next full screen run.
const NEXT: &str = "NextSaver";
/// Far more than any settings need, in bytes.
const LARGEST: usize = 1 << 20;

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Options {
    /// The file names of the savers not to choose. Those left out are remembered, rather than
    /// those let in, so that a newly installed saver is chosen without being asked for.
    pub excluded: Vec<String>,
}

impl Options {
    /// Reads JSON, falling back to the defaults if it is unusable.
    pub fn from_json(json: &str) -> Self {
        serde_json::from_str(json).unwrap_or_default()
    }

    /// Whether the saver with this file name may be chosen.
    pub fn includes(&self, file: &str) -> bool {
        !self.excluded.iter().any(|x| x.eq_ignore_ascii_case(file))
    }

    pub fn load() -> Self {
        Self::stored(KEY).unwrap_or_default()
    }

    /// What is saved under a registry key of the user's, if anything.
    pub fn stored(key: &str) -> Option<Self> {
        read(key, VALUE).map(|text| Self::from_json(&text))
    }

    pub fn save(&self) -> std::io::Result<()> {
        write(KEY, VALUE, &serde_json::to_string(self)?)
    }
}

/// Keeps the file name of the saver the preview box shows, so that the next full screen run can
/// be the same one, as when the Preview button beside the box is pressed.
pub fn remember_next(file: &str) {
    // Nothing is lost but the match, and there is nowhere in a preview to say so.
    let _ = write(KEY, NEXT, file);
}

/// The file name remembered for this run, if any. It is forgotten, so that later runs are random.
pub fn take_next() -> Option<String> {
    let file = read(KEY, NEXT)?;
    let (key, value) = (wide(KEY), wide(NEXT));
    // SAFETY: The strings are NUL terminated and outlive the call.
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr()) };
    Some(file)
}

/// A string under a registry key of the user's, if there is one.
fn read(key: &str, value: &str) -> Option<String> {
    let (key, value) = (wide(key), wide(value));
    // Ask how large the value is first, so that none is cut off.
    let mut bytes = 0u32;
    // SAFETY: The strings are NUL terminated. No buffer is given, so only the size is written,
    // to `bytes`.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut bytes,
        )
    };
    if status != 0 || bytes as usize > LARGEST {
        return None;
    }
    let mut buffer = vec![0u16; bytes as usize / 2 + 1];
    bytes = (buffer.len() * 2) as u32;
    // SAFETY: The strings are NUL terminated, and `bytes` is the size of `buffer`, so the value
    // cannot overrun it.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != 0 {
        return None;
    }
    let text = String::from_utf16_lossy(&buffer[..(bytes as usize / 2).min(buffer.len())]);
    Some(text.trim_end_matches('\0').to_string())
}

fn write(key: &str, value: &str, text: &str) -> std::io::Result<()> {
    let text = wide(text);
    let (key, value) = (wide(key), wide(value));
    let mut handle: HKEY = null_mut();
    // SAFETY: The string is NUL terminated, and `handle` is a local for the call to fill.
    let mut status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            0,
            null(),
            0,
            KEY_WRITE,
            null(),
            &mut handle,
            null_mut(),
        )
    };
    if status == 0 {
        // SAFETY: `handle` was just opened, and the size is that of `json` in bytes.
        status = unsafe {
            RegSetValueExW(
                handle,
                value.as_ptr(),
                0,
                REG_SZ,
                text.as_ptr().cast(),
                size_of_val(text.as_slice()) as u32,
            )
        };
        // SAFETY: `handle` is open, and is not used again.
        unsafe { RegCloseKey(handle) };
    }
    match status {
        0 => Ok(()),
        code => Err(std::io::Error::from_raw_os_error(code as i32)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let json = r#"{"Excluded":["Bubbles.scr"]}"#;
        let options = Options::from_json(json);
        assert!(!options.includes("bubbles.SCR"));
        assert!(options.includes("Mystify.scr"));
        assert_eq!(serde_json::to_string(&options).unwrap(), json);
    }

    #[test]
    fn survives_bad_values() {
        assert_eq!(Options::from_json(""), Options::default());
        assert_eq!(Options::from_json(r#"{"Excluded":7}"#), Options::default());
    }
}
