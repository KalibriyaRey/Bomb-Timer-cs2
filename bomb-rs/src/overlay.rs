use std::path::Path;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleA;
use windows::Win32::UI::WindowsAndMessaging::*;

const TIMER_START: i32 = 40;
const COOLDOWN_MS: u64 = 1500;
const WARNING_AT: i32 = 10;

struct TimerState {
    active: bool,
    seconds_left: i32,
    start_time: std::time::Instant,
    last_seen_red: std::time::Instant,
}

impl TimerState {
    fn new() -> Self {
        Self {
            active: false,
            seconds_left: TIMER_START,
            start_time: std::time::Instant::now(),
            last_seen_red: std::time::Instant::now(),
        }
    }
}

struct OverlayShared {
    timer: Mutex<TimerState>,
    config_path: Option<String>,
    window_x: AtomicI32,
    window_y: AtomicI32,
}

pub struct Overlay {
    hwnd: HWND,
    shared: Arc<OverlayShared>,
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            LRESULT(HTCAPTION as isize)
        }

        WM_EXITSIZEMOVE => {
            unsafe {
                let ptr = GetWindowLongPtrA(hwnd, GWLP_USERDATA);
                if ptr != 0 {
                    let shared = &*(ptr as *const Arc<OverlayShared>);
                    let mut rect = RECT::default();
                    if GetWindowRect(hwnd, &mut rect).is_ok() {
                        let new_x = rect.left;
                        let new_y = rect.top;
                        shared.window_x.store(new_x, Ordering::SeqCst);
                        shared.window_y.store(new_y, Ordering::SeqCst);
                        if let Some(ref path) = shared.config_path {
                            save_overlay_position(path, new_x, new_y);
                        }
                    }
                }
            }
            unsafe { DefWindowProcA(hwnd, msg, wparam, lparam) }
        }

        WM_PAINT => {
            unsafe {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);

                let hdc_mem = CreateCompatibleDC(hdc);
                let hbm = CreateCompatibleBitmap(hdc, rect.right, rect.bottom);
                if hbm.is_invalid() {
                    let _ = EndPaint(hwnd, &ps);
                    return LRESULT(0);
                }
                SelectObject(hdc_mem, hbm);

                let bg = CreateSolidBrush(COLORREF(0));
                if !bg.is_invalid() {
                    FillRect(hdc_mem, &rect, bg);
                    let _ = DeleteObject(bg);
                }

                let ptr = GetWindowLongPtrA(hwnd, GWLP_USERDATA);
                if ptr != 0 {
                    let shared = &*(ptr as *const Arc<OverlayShared>);
                    if let Ok(state) = shared.timer.lock() {
                        if state.active {
                            let text = state.seconds_left.to_string();
                            let text_bytes = text.as_bytes().to_vec();

                            let hfont = CreateFontA(
                                52, 0, 0, 0, 800, 0, 0, 0, 1, 8, 0, 5, 2,
                                windows::core::s!("Segoe UI"),
                            );
                            if !hfont.is_invalid() {
                                SelectObject(hdc_mem, hfont);

                                let color = if state.seconds_left <= WARNING_AT {
                                    COLORREF(0x003232FF)
                                } else {
                                    COLORREF(0x00FFFFFF)
                                };
                                SetTextColor(hdc_mem, color);
                                SetBkMode(hdc_mem, TRANSPARENT);

                                let mut text_mut = text_bytes.clone();
                                DrawTextA(
                                    hdc_mem,
                                    &mut text_mut,
                                    &mut rect,
                                    DT_CENTER | DT_TOP | DT_SINGLELINE,
                                );

                                let _ = DeleteObject(hfont);
                            }
                        }
                    }
                }

                let _ = BitBlt(hdc, 0, 0, rect.right, rect.bottom, hdc_mem, 0, 0, SRCCOPY);
                let _ = DeleteObject(hbm);
                let _ = DeleteDC(hdc_mem);
                let _ = EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }

        WM_DESTROY => {
            unsafe {
                let ptr = GetWindowLongPtrA(hwnd, GWLP_USERDATA);
                if ptr != 0 {
                    drop(Box::from_raw(
                        ptr as *mut Arc<OverlayShared>,
                    ));
                }
                PostQuitMessage(0);
            }
            LRESULT(0)
        }

        _ => unsafe { DefWindowProcA(hwnd, msg, wparam, lparam) },
    }
}

fn save_overlay_position(path: &str, x: i32, y: i32) {
    let path = Path::new(path);
    if let Ok(mut cfg) = crate::config::Config::load(path) {
        cfg.overlay.x = x;
        cfg.overlay.y = y;
        let _ = cfg.save(path);
    }
}

impl Overlay {
    pub fn new(
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        config_path: Option<String>,
    ) -> Result<Self, anyhow::Error> {
        let shared = Arc::new(OverlayShared {
            timer: Mutex::new(TimerState::new()),
            config_path,
            window_x: AtomicI32::new(x),
            window_y: AtomicI32::new(y),
        });

        unsafe {
            let instance = GetModuleHandleA(None)?;

            let class_name = windows::core::s!("BombTimerOverlay");

            let wc = WNDCLASSA {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wnd_proc),
                hInstance: instance.into(),
                hbrBackground: HBRUSH(6 as _),
                lpszClassName: class_name,
                ..Default::default()
            };

            let atom = RegisterClassA(&wc);
            if atom == 0 {
                return Err(anyhow::anyhow!("RegisterClassA failed"));
            }

            let hwnd = CreateWindowExA(
                WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
                class_name,
                windows::core::PCSTR(std::ptr::null()),
                WS_POPUP,
                x,
                y,
                width,
                height,
                None,
                None,
                instance,
                None,
            )?;

            let ptr = Box::into_raw(Box::new(shared.clone()));
            SetWindowLongPtrA(hwnd, GWLP_USERDATA, ptr as isize);

            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_COLORKEY);
            let _ = ShowWindow(hwnd, SW_SHOW);

            Ok(Self { hwnd, shared })
        }
    }

    pub fn set_red_detected(&self, detected: bool) {
        let now = std::time::Instant::now();
        if let Ok(mut state) = self.shared.timer.lock() {
            if detected {
                state.last_seen_red = now;
                if !state.active {
                    state.active = true;
                    state.start_time = now;
                    state.seconds_left = TIMER_START;
                    unsafe { let _ = InvalidateRect(self.hwnd, None, false); }
                }
            }

            if state.active {
                let offline = now.duration_since(state.last_seen_red).as_millis() as u64;
                if offline > COOLDOWN_MS {
                    state.active = false;
                    unsafe { let _ = InvalidateRect(self.hwnd, None, false); }
                } else {
                    let elapsed = now.duration_since(state.start_time).as_secs() as i32;
                    let current = TIMER_START - elapsed;
                    let new_val = if current < 0 { 0 } else { current };
                    if new_val != state.seconds_left {
                        state.seconds_left = new_val;
                        unsafe { let _ = InvalidateRect(self.hwnd, None, false); }
                    }
                }
            }
        }
    }

    pub fn process_messages(&self) -> bool {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageA(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return false;
                }
                let _ = DispatchMessageA(&msg);
            }
        }
        true
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
