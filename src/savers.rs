//! The installed screen savers: finding them, naming them and running one.
//!
//! This program does not claim the `CodeGator_ScreenSaverRunning` mutex that CodeGator's other
//! savers share, so that the one it starts is free to.

use crate::options::{self, Options};
use crate::win::wide;
use std::hash::{BuildHasher, RandomState};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::JobObjects::*;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Threading::INFINITE;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Never chosen: this saver, the name its prototype had, and Windows' blank one.
const NEVER: [&str; 3] = ["RandomScreenSaver.scr", "Random.scr", "scrnsave.scr"];

/// A screen saver's file name, which is what the settings remember it by.
pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

fn is_saver(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("scr"))
}

/// The screen savers in these folders, each name once, in order of name.
fn find(folders: &[PathBuf], own: &str) -> Vec<PathBuf> {
    let mut seen: Vec<String> = NEVER.iter().map(|n| n.to_lowercase()).collect();
    seen.push(own.to_lowercase());
    let mut found = Vec::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for path in entries.filter_map(|e| e.ok().map(|e| e.path())) {
            let name = file_name(&path).to_lowercase();
            if is_saver(&path) && path.is_file() && !seen.contains(&name) {
                seen.push(name);
                found.push(path);
            }
        }
    }
    found.sort_by_key(|path| file_name(path).to_lowercase());
    found
}

/// Every installed screen saver that could be chosen: those Windows itself lists.
pub fn installed() -> Vec<PathBuf> {
    let Some(windows) = std::env::var_os("SystemRoot").map(PathBuf::from) else {
        return Vec::new();
    };
    let own = std::env::current_exe().map_or_else(|_| String::new(), |p| file_name(&p));
    find(&[windows.join("System32"), windows], &own)
}

/// The name Windows shows for a screen saver: its string 1, or else its file name.
pub fn display_name(path: &Path) -> String {
    let file = wide(&path.to_string_lossy());
    let mut text = [0u16; 256];
    // SAFETY: The strings are NUL terminated and outlive the calls, the module is loaded as data
    // only and freed once, and the buffer's true length is given.
    let length = unsafe {
        let module = LoadLibraryExW(file.as_ptr(), null_mut(), LOAD_LIBRARY_AS_DATAFILE);
        if module.is_null() {
            0
        } else {
            let length = LoadStringW(module, 1, text.as_mut_ptr(), text.len() as i32);
            FreeLibrary(module);
            length
        }
    };
    if length > 0 {
        String::from_utf16_lossy(&text[..length as usize])
    } else {
        path.file_stem()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    }
}

/// Ends the chosen saver if this program is ended, as Windows may do.
struct Job(HANDLE);

impl Job {
    fn holding(child: &Child) -> Option<Self> {
        // SAFETY: No name or security attributes are given.
        let handle = unsafe { CreateJobObjectW(null(), null()) };
        if handle.is_null() {
            return None;
        }
        let job = Self(handle);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: Both handles are open, and `limits` is of the type and size the class expects.
        let held = unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            ) != 0
                && AssignProcessToJobObject(job.0, child.as_raw_handle()) != 0
        };
        held.then_some(job)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: The handle is our own, and is not used again.
        unsafe { CloseHandle(self.0) };
    }
}

/// Waits for the chosen saver to end, reading this program's messages all the while. Until it
/// waits for one, Windows takes it to be still starting: the pointer shows as busy, and Screen
/// Saver Settings, which starts the preview, hangs.
fn wait(child: &mut Child) -> std::io::Result<()> {
    let process: HANDLE = child.as_raw_handle();
    let mut message = MSG::default();
    loop {
        // SAFETY: `message` is a local, filled before it is used, and `process` stays open for as
        // long as `child` is borrowed.
        let woken = unsafe {
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
            MsgWaitForMultipleObjects(1, &process, FALSE, INFINITE, QS_ALLINPUT)
        };
        // Anything but a message: the saver has ended, or the wait failed and the one below will do.
        if woken != WAIT_OBJECT_0 + 1 {
            return child.wait().map(drop);
        }
    }
}

/// Where in `choices` the wanted saver is, or else a place picked by `random`.
fn choose(choices: &[PathBuf], wanted: Option<&str>, random: u64) -> usize {
    wanted
        .and_then(|wanted| {
            choices
                .iter()
                .position(|path| file_name(path).eq_ignore_ascii_case(wanted))
        })
        .unwrap_or(random as usize % choices.len())
}

/// Starts one of the chosen savers, full screen or in the `preview` window, and waits for it, so that Windows sees a screen
/// saver running for as long as one is. Does nothing when there is none to choose.
pub fn run(options: &Options, preview: Option<isize>) -> Result<(), String> {
    let args = match preview {
        Some(window) => vec!["/p".to_string(), window.to_string()],
        None => vec!["/s".to_string()],
    };
    // A full screen run is the one the preview box last showed, if it has not been run since.
    let mut wanted = match preview {
        Some(_) => None,
        None => options::take_next(),
    };
    let mut choices: Vec<PathBuf> = installed()
        .into_iter()
        .filter(|path| options.includes(&file_name(path)))
        .collect();
    let mut failure = Ok(());
    while !choices.is_empty() {
        // The standard library's hasher is keyed at random, which is random enough for this.
        let random = RandomState::new().hash_one(0);
        let at = choose(&choices, wanted.take().as_deref(), random);
        let path = choices.swap_remove(at);
        match Command::new(&path).args(&args).spawn() {
            Ok(mut child) => {
                let _job = Job::holding(&child);
                if preview.is_some() {
                    options::remember_next(&file_name(&path));
                }
                return wait(&mut child).map_err(|e| e.to_string());
            }
            // One that will not start is passed over for another.
            Err(error) => failure = Err(format!("{}: {error}", path.display())),
        }
    }
    failure
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chooses_the_wanted_saver_when_it_may() {
        let choices = [PathBuf::from("A.scr"), PathBuf::from("B.scr")];
        assert_eq!(choose(&choices, Some("b.SCR"), 0), 1);
        assert_eq!(choose(&choices, Some("Gone.scr"), 3), 1);
        assert_eq!(choose(&choices, None, 2), 0);
    }

    #[test]
    fn finds_each_saver_once_and_never_itself() {
        let root = std::env::temp_dir().join(format!("RandomScreenSaver-{}", std::process::id()));
        let (first, second) = (root.join("first"), root.join("second"));
        std::fs::create_dir_all(&first).unwrap();
        std::fs::create_dir_all(&second).unwrap();
        for name in [
            "b.scr",
            "Own.scr",
            "scrnsave.scr",
            "Random.scr",
            "notes.txt",
        ] {
            std::fs::write(first.join(name), "").unwrap();
        }
        for name in ["A.SCR", "B.scr"] {
            std::fs::write(second.join(name), "").unwrap();
        }
        let found = find(&[first.clone(), second.clone()], "own.scr");
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, [second.join("A.SCR"), first.join("b.scr")]);
    }
}
