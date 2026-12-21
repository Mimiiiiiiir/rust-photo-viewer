#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    ffi::OsStr,
    mem::{size_of, zeroed},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::{
        Gdi::{BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, GetClientRect, InvalidateRect, PAINTSTRUCT, SetBkMode, TRANSPARENT},
        GdiPlus::{
            GdipCreateFromHDC, GdipDeleteGraphics, GdipDisposeImage, GdipDrawImageRectI,
            GdipGetImageHeight, GdipGetImageWidth, GdipLoadImageFromFile,
            GdiplusShutdown, GdiplusStartup, GdiplusStartupInput, GpImage, ULONG_PTR,
        },
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{InitCommonControls, ICC_STANDARD_CLASSES},
        Controls::Dialogs::{GetOpenFileNameW, OPENFILENAMEW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST},
        WindowsAndMessaging::*,
    },
};

const ID_OPEN: i32 = 1001;
const ID_PREV: i32 = 1002;
const ID_NEXT: i32 = 1003;
const ID_FIT: i32 = 1004;
const ID_ACTUAL: i32 = 1005;
const ID_ROTATE: i32 = 1006;
const ID_SLIDESHOW: i32 = 1007;

const CLASS_NAME: &str = "RustPhotoViewerWindow";
const WINDOW_TITLE: &str = "Rust Photo Viewer";

struct AppState {
    current: Option<PathBuf>,
    files: Vec<PathBuf>,
    image: *mut GpImage,
    gdip_token: ULONG_PTR,
    fit: bool,
    zoom: f32,
    rotation: u32,
}

static mut APP: Option<AppState> = None;

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}
fn wide_str(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn state_mut() -> &'static mut AppState {
    APP.as_mut().expect("application state")
}

unsafe fn set_image(path: PathBuf, hwnd: HWND) {
    let state = state_mut();
    if !state.image.is_null() {
        GdipDisposeImage(state.image);
        state.image = null_mut();
    }
    let path_w = wide(path.as_os_str());
    if GdipLoadImageFromFile(path_w.as_ptr(), &mut state.image) == 0 {
        state.current = Some(path.clone());
        state.fit = true;
        state.zoom = 1.0;
        state.rotation = 0;
        let parent = path.parent().unwrap_or(Path::new("."));
        state.files = std::fs::read_dir(parent)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file() && is_supported(p))
            .collect();
        state.files.sort();
        let title = format!("{} - {}", path.file_name().unwrap_or_default().to_string_lossy(), WINDOW_TITLE);
        SetWindowTextW(hwnd, wide_str(&title).as_ptr());
    }
    InvalidateRect(hwnd, null(), 1);
}

fn is_supported(path: &Path) -> bool {
    matches!(
        path.extension().and_then(OsStr::to_str).unwrap_or("").to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "png" | "bmp" | "gif" | "tif" | "tiff"
    )
}

unsafe fn open_dialog(hwnd: HWND) {
    let mut file = [0u16; 32768];
    let filter = wide_str("Image files\0*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.tif;*.tiff\0All files\0*.*\0");
    let mut ofn: OPENFILENAMEW = zeroed();
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = hwnd;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file.as_mut_ptr();
    ofn.nMaxFile = file.len() as u32;
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
    if GetOpenFileNameW(&mut ofn) != 0 {
        let len = file.iter().position(|c| *c == 0).unwrap_or(0);
        let path = PathBuf::from(String::from_utf16_lossy(&file[..len]));
        set_image(path, hwnd);
    }
}

unsafe fn move_image(hwnd: HWND, delta: isize) {
    let state = state_mut();
    if state.files.is_empty() { return; }
    let current = state.current.as_ref();
    let index = current.and_then(|p| state.files.iter().position(|x| x == p)).unwrap_or(0);
    let next = (index as isize + delta).rem_euclid(state.files.len() as isize) as usize;
    let path = state.files[next].clone();
    set_image(path, hwnd);
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            InitCommonControls(ICC_STANDARD_CLASSES);
            let labels = [
                (ID_OPEN, "Open"),
                (ID_PREV, "◀"),
                (ID_NEXT, "▶"),
                (ID_FIT, "Fit"),
                (ID_ACTUAL, "100%"),
                (ID_ROTATE, "Rotate"),
                (ID_SLIDESHOW, "Slideshow"),
            ];
            for (id, label) in labels {
                let text = wide_str(label);
                CreateWindowExW(
                    0, wide_str("BUTTON").as_ptr(), text.as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
                    0, 0, 80, 32, hwnd, id as isize as _, GetModuleHandleW(null()), null(),
                );
            }
            0
        }
        WM_SIZE => {
            let width = (lparam as u32 & 0xffff) as i32;
            let height = ((lparam as u32 >> 16) & 0xffff) as i32;
            let labels = [ID_OPEN, ID_PREV, ID_NEXT, ID_FIT, ID_ACTUAL, ID_ROTATE, ID_SLIDESHOW];
            let widths = [82, 42, 42, 64, 64, 82, 100];
            let total: i32 = widths.iter().sum::<i32>() + 6 * 8;
            let mut x = ((width - total) / 2).max(8);
            for (i, id) in labels.iter().enumerate() {
                let child = GetDlgItem(hwnd, *id);
                MoveWindow(child, x, height - 48, widths[i], 32, 1);
                x += widths[i] + 8;
            }
            InvalidateRect(hwnd, null(), 1);
            0
        }
        WM_COMMAND => {
            match (wparam & 0xffff) as i32 {
                ID_OPEN => open_dialog(hwnd),
                ID_PREV => move_image(hwnd, -1),
                ID_NEXT => move_image(hwnd, 1),
                ID_FIT => { state_mut().fit = true; InvalidateRect(hwnd, null(), 1); }
                ID_ACTUAL => { state_mut().fit = false; state_mut().zoom = 1.0; InvalidateRect(hwnd, null(), 1); }
                ID_ROTATE => { state_mut().rotation = (state_mut().rotation + 90) % 360; InvalidateRect(hwnd, null(), 1); }
                ID_SLIDESHOW => MessageBoxW(hwnd, wide_str("Slideshow mode will be added in the next milestone.").as_ptr(), wide_str(WINDOW_TITLE).as_ptr(), MB_OK | MB_ICONINFORMATION),
                _ => {}
            }
            0
        }
        WM_KEYDOWN => {
            match wparam as u32 {
                VK_LEFT => move_image(hwnd, -1),
                VK_RIGHT => move_image(hwnd, 1),
                VK_O => open_dialog(hwnd),
                VK_ESCAPE => PostMessageW(hwnd, WM_CLOSE, 0, 0),
                _ => {}
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut client: RECT = zeroed();
            GetClientRect(hwnd, &mut client);
            let brush = CreateSolidBrush(0x00F0F0F0);
            FillRect(hdc, &client, brush);
            DeleteObject(brush);
            let state = state_mut();
            if !state.image.is_null() {
                let mut iw = 0u32;
                let mut ih = 0u32;
                GdipGetImageWidth(state.image, &mut iw);
                GdipGetImageHeight(state.image, &mut ih);
                let area_w = (client.right - client.left - 32).max(1) as f32;
                let area_h = (client.bottom - client.top - 64).max(1) as f32;
                let (mut dw, mut dh) = (iw as f32 * state.zoom, ih as f32 * state.zoom);
                if state.fit {
                    let scale = (area_w / iw.max(1) as f32).min(area_h / ih.max(1) as f32).min(1.0);
                    dw = iw as f32 * scale;
                    dh = ih as f32 * scale;
                }
                let x = ((client.right as f32 - dw) / 2.0) as i32;
                let y = ((client.bottom as f32 - 48.0 - dh) / 2.0).max(8.0) as i32;
                let mut graphics = null_mut();
                if GdipCreateFromHDC(hdc, &mut graphics) == 0 {
                    // Rotation support is queued for the next rendering milestone.
                    GdipDrawImageRectI(graphics, state.image, x, y, dw as i32, dh as i32);
                    GdipDeleteGraphics(graphics);
                }
            } else {
                let hint = wide_str("Open an image to get started");
                SetBkMode(hdc, TRANSPARENT);
                let mut r = client;
                r.bottom -= 52;
                DrawTextW(hdc, hint.as_ptr(), -1, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_DESTROY => {
            let state = state_mut();
            if !state.image.is_null() { GdipDisposeImage(state.image); }
            GdiplusShutdown(state.gdip_token);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    unsafe {
        let input = GdiplusStartupInput { GdiplusVersion: 1, DebugEventCallback: None, SuppressBackgroundThread: 0, SuppressExternalCodecs: 0 };
        let mut token: ULONG_PTR = 0;
        GdiplusStartup(&mut token, &input, null_mut());
        APP = Some(AppState { current: None, files: Vec::new(), image: null_mut(), gdip_token: token, fit: true, zoom: 1.0, rotation: 0 });

        let instance = GetModuleHandleW(null());
        let class = wide_str(CLASS_NAME);
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance,
            hCursor: LoadCursorW(0, IDC_ARROW),
            hbrBackground: (COLOR_WINDOW + 1) as _,
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&wc);
        let title = wide_str(WINDOW_TITLE);
        let hwnd = CreateWindowExW(
            0, class.as_ptr(), title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT, CW_USEDEFAULT, 1100, 760,
            0, 0, instance, null(),
        );
        if hwnd == 0 { return; }
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
