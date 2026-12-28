//! The settings dialog, and the helpers it shares with the About window.

use crate::about;
use crate::options::Options;
use crate::savers;
use crate::win::{TITLE, error_box_over, instance, wide};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = "RandomScreenSaver_Dialog";

const ID_OK: i32 = IDOK;
const ID_CANCEL: i32 = IDCANCEL;
const ID_ABOUT: i32 = 100;
const ID_LIST: i32 = 101;
const ID_ALL: i32 = 102;
const ID_NONE: i32 = 103;

/// The bits of a list item's state that hold its check box, and their two values.
const CHECK_BITS: u32 = 0xF000;
const UNCHECKED: u32 = 1 << 12;
const CHECKED: u32 = 2 << 12;

thread_local! {
    static FONT: RefCell<HFONT> = const { RefCell::new(null_mut()) };
}

/// Scales a 96 DPI measurement to the system DPI.
pub(crate) fn scale(value: i32) -> i32 {
    // SAFETY: Takes no pointers.
    value * unsafe { GetDpiForSystem() } as i32 / 96
}

pub(crate) fn make_font(points: f32, weight: u32) -> HFONT {
    let face = wide("Segoe UI");
    // SAFETY: The strings are NUL terminated and outlive the call.
    unsafe {
        CreateFontW(
            -((points * GetDpiForSystem() as f32 / 72.0).round() as i32),
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            0,
            face.as_ptr(),
        )
    }
}

pub(crate) fn child(
    parent: HWND,
    class: &str,
    text: &str,
    style: u32,
    id: i32,
    [x, y, width, height]: [i32; 4],
) -> HWND {
    let (class, text) = (wide(class), wide(text));
    // SAFETY: The strings are NUL terminated and outlive the call. The font lasts as long as the
    // controls that use it.
    unsafe {
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            text.as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            scale(x),
            scale(y),
            scale(width),
            scale(height),
            parent,
            id as usize as HMENU,
            instance(),
            null(),
        );
        let font = FONT.with(|font| *font.borrow());
        SendMessageW(window, WM_SETFONT, font as WPARAM, 1);
        window
    }
}

/// A standard Windows push button.
fn button(parent: HWND, text: &str, style: u32, id: i32, bounds: [i32; 4]) {
    child(parent, "BUTTON", text, WS_TABSTOP | style, id, bounds);
}

/// A list with a check box by each of `items`, ticked as it says.
fn check_list(parent: HWND, id: i32, items: &[(String, bool)], bounds: [i32; 4]) -> HWND {
    let style = WS_TABSTOP | WS_BORDER | LVS_REPORT | LVS_NOCOLUMNHEADER | LVS_SINGLESEL;
    let list = child(parent, "SysListView32", "", style, id, bounds);
    let column = LVCOLUMNW {
        mask: LVCF_WIDTH,
        // Leaves room for the scroll bar.
        cx: scale(bounds[2]) - scale(24),
        ..Default::default()
    };
    // SAFETY: The structures and strings outlive the calls, which copy what they keep.
    unsafe {
        SendMessageW(
            list,
            LVM_SETEXTENDEDLISTVIEWSTYLE,
            0,
            (LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT) as LPARAM,
        );
        SendMessageW(list, LVM_INSERTCOLUMNW, 0, &column as *const _ as LPARAM);
        for (index, (name, on)) in items.iter().enumerate() {
            let mut text = wide(name);
            let item = LVITEMW {
                mask: LVIF_TEXT,
                iItem: index as i32,
                pszText: text.as_mut_ptr(),
                ..Default::default()
            };
            SendMessageW(list, LVM_INSERTITEMW, 0, &item as *const _ as LPARAM);
            set_checked(list, index, *on);
        }
    }
    list
}

fn set_checked(list: HWND, index: usize, on: bool) {
    let item = LVITEMW {
        stateMask: CHECK_BITS,
        state: if on { CHECKED } else { UNCHECKED },
        ..Default::default()
    };
    // SAFETY: `item` outlives the call. A handle that is stale or null only makes it fail.
    unsafe { SendMessageW(list, LVM_SETITEMSTATE, index, &item as *const _ as LPARAM) };
}

fn is_checked(list: HWND, index: usize) -> bool {
    // SAFETY: A handle that is stale or null only makes the call fail. The message carries no
    // pointer.
    let state = unsafe { SendMessageW(list, LVM_GETITEMSTATE, index, CHECK_BITS as LPARAM) };
    state as u32 & CHECK_BITS == CHECKED
}

fn item_count(list: HWND) -> usize {
    // SAFETY: A handle that is stale or null only makes the call fail. The message carries no
    // pointer.
    unsafe { SendMessageW(list, LVM_GETITEMCOUNT, 0, 0) as usize }
}

/// Creates a fixed size dialog, centered over its owner or the screen.
pub(crate) fn dialog(
    title: &str,
    owner: HWND,
    width: i32,
    height: i32,
    procedure: WNDPROC,
) -> HWND {
    // One class for each kind of dialog, as a class has one window procedure.
    let kind = procedure.map_or(0, |p| p as usize);
    let (class, title) = (wide(&format!("{CLASS}{kind:x}")), wide(title));
    let style = WS_CAPTION | WS_SYSMENU;
    // SAFETY: `registration`, the strings and the rectangles outlive the calls that use them, and
    // the procedure has the signature Windows expects.
    unsafe {
        let registration = WNDCLASSW {
            lpfnWndProc: procedure,
            hInstance: instance(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE + 1) as usize as HBRUSH,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        // Fails harmlessly when the class is already registered.
        RegisterClassW(&registration);

        let mut frame = RECT {
            right: scale(width),
            bottom: scale(height),
            ..Default::default()
        };
        AdjustWindowRectEx(&mut frame, style, FALSE, 0);
        let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);

        let mut area = RECT {
            right: GetSystemMetrics(SM_CXSCREEN),
            bottom: GetSystemMetrics(SM_CYSCREEN),
            ..Default::default()
        };
        if !owner.is_null() {
            GetWindowRect(owner, &mut area);
        }
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            style,
            (area.left + area.right - width) / 2,
            (area.top + area.bottom - height) / 2,
            width,
            height,
            owner,
            null_mut(),
            instance(),
            null(),
        )
    }
}

/// For a dialog's `WM_NCDESTROY`. A dialog destroyed by a message that another
/// program sent leaves `run_dialog` waiting, so this gives it one to wake on.
///
/// # Safety
///
/// The arguments must be the ones Windows gave the dialog's procedure.
pub(crate) unsafe fn dialog_gone(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: The caller passes what Windows gave its window procedure.
    unsafe {
        PostMessageW(null_mut(), WM_NULL, 0, 0);
        DefWindowProcW(window, message, wparam, lparam)
    }
}

/// Handles messages until the dialog is destroyed.
pub(crate) fn run_dialog(window: HWND) {
    // SAFETY: `message` is a local, filled before it is used.
    unsafe {
        ShowWindow(window, SW_SHOW);
        let mut message = MSG::default();
        while IsWindow(window) != 0 && GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(window, &message) == 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

thread_local! {
    /// The file name of each saver listed, in the order of the list.
    static FILES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub fn show(options: &Options) {
    let controls = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_LISTVIEW_CLASSES | ICC_LINK_CLASS | ICC_STANDARD_CLASSES,
    };
    // SAFETY: `controls` outlives the call.
    unsafe { InitCommonControlsEx(&controls) };
    FONT.with(|font| *font.borrow_mut() = make_font(9.75, FW_NORMAL));

    let title = format!("{TITLE} Settings");
    let window = dialog(&title, null_mut(), 360, 370, Some(settings_proc));

    child(
        window,
        "STATIC",
        "Choose from these screen savers:",
        0,
        -1,
        [12, 9, 336, 23],
    );
    let mut items = Vec::new();
    let mut files = Vec::new();
    for path in savers::installed() {
        let file = savers::file_name(&path);
        items.push((savers::display_name(&path), options.includes(&file)));
        files.push(file);
    }
    FILES.with(|cell| *cell.borrow_mut() = files);
    check_list(window, ID_LIST, &items, [12, 33, 336, 248]);

    button(window, "Select all", 0, ID_ALL, [12, 290, 90, 28]);
    button(window, "Select none", 0, ID_NONE, [110, 290, 90, 28]);
    button(window, "About", 0, ID_ABOUT, [12, 330, 82, 28]);
    button(
        window,
        "OK",
        BS_DEFPUSHBUTTON as u32,
        ID_OK,
        [178, 330, 82, 28],
    );
    button(window, "Cancel", 0, ID_CANCEL, [266, 330, 82, 28]);

    run_dialog(window);
}

/// Returns false when nothing was saved.
fn save(dialog: HWND) -> bool {
    // SAFETY: A handle that is stale or null only makes the call fail.
    let list = unsafe { GetDlgItem(dialog, ID_LIST) };
    let count = item_count(list);
    if count > 0 && !(0..count).any(|i| is_checked(list, i)) {
        error_box_over(dialog, "Please select at least one screen saver.");
        return false;
    }
    let mut options = Options::load();
    FILES.with(|cell| {
        let files = cell.borrow();
        // A saver that is not installed just now keeps its place among those left out.
        options
            .excluded
            .retain(|x| !files.iter().any(|f| f.eq_ignore_ascii_case(x)));
        options.excluded.extend(
            files
                .iter()
                .enumerate()
                .filter(|&(i, _)| !is_checked(list, i))
                .map(|(_, file)| file.clone()),
        );
    });
    if let Err(error) = options.save() {
        error_box_over(
            dialog,
            &format!("Failed to save the options!\nError: {error}"),
        );
        return false;
    }
    true
}

fn check_all(dialog: HWND, on: bool) {
    // SAFETY: A handle that is stale or null only makes the call fail.
    let list = unsafe { GetDlgItem(dialog, ID_LIST) };
    for index in 0..item_count(list) {
        set_checked(list, index, on);
    }
}

unsafe extern "system" fn settings_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        // SAFETY: These are the arguments Windows passed to the window procedure.
        WM_NCDESTROY => return unsafe { dialog_gone(window, message, wparam, lparam) },
        WM_COMMAND => match i32::from(wparam as u16) {
            ID_OK => {
                if save(window) {
                    // SAFETY: A handle that is stale or null only makes the call fail.
                    unsafe { DestroyWindow(window) };
                }
            }
            // SAFETY: A handle that is stale or null only makes the call fail.
            ID_CANCEL => unsafe {
                DestroyWindow(window);
            },
            ID_ABOUT => about::show(window),
            ID_ALL => check_all(window, true),
            ID_NONE => check_all(window, false),
            _ => {}
        },
        // SAFETY: These are the arguments Windows passed to the window procedure.
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    0
}
