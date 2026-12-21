use std::cell::RefCell;
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_ESCAPE, VK_LEFT, VK_LMENU, VK_LWIN, VK_MENU, VK_P, VK_RIGHT, VK_RMENU, VK_RWIN, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    HHOOK, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN,
    WM_SYSKEYUP,
};

use crate::core::error::AppError;
use crate::core::types::EdgeSide;

/// Discrete events emitted from the low-level hook thread to the background orchestrator.
///
/// Privacy invariant (SRS NFR-05): Never carries arbitrary keystrokes — only matched control actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookEvent {
    PeekPressed,
    PeekReleased,
    PinRequested,
    DockToggleActive(EdgeSide),
    EscapePressed,
}

/// Pure, allocation-free Virtual-Key matcher used inside the `WH_KEYBOARD_LL` callback (<0.1ms).
///
/// Default bindings per SRS UC-01 / UC-02:
/// - Peek Hold: `Alt + Space` (hold to open, release to retract)
/// - Pin while peeking: `P`
/// - Dock / Undock active window: `Win + Alt + Right` or `Win + Alt + Left`
#[derive(Debug, Clone)]
pub struct HotkeyMatcher {
    peek_vk: u32,
    alt_down: bool,
    win_down: bool,
    peek_active: bool,
}

impl Default for HotkeyMatcher {
    fn default() -> Self {
        Self::new(u32::from(VK_SPACE.0))
    }
}

impl HotkeyMatcher {
    pub const fn new(peek_vk: u32) -> Self {
        Self {
            peek_vk,
            alt_down: false,
            win_down: false,
            peek_active: false,
        }
    }

    /// Processes a raw Virtual-Key transition and returns a matched [`HookEvent`], if any.
    /// Does not store or log unmatched keys.
    pub fn process_key(&mut self, vk_code: u32, is_key_down: bool) -> Option<HookEvent> {
        let is_alt = vk_code == u32::from(VK_LMENU.0)
            || vk_code == u32::from(VK_RMENU.0)
            || vk_code == u32::from(VK_MENU.0);
        let is_win = vk_code == u32::from(VK_LWIN.0) || vk_code == u32::from(VK_RWIN.0);

        if is_alt {
            self.alt_down = is_key_down;
            if !is_key_down && self.peek_active {
                self.peek_active = false;
                return Some(HookEvent::PeekReleased);
            }
            return None;
        }

        if is_win {
            self.win_down = is_key_down;
            return None;
        }

        // Peek Hold: Alt + peek_vk (default Space)
        if vk_code == self.peek_vk {
            if is_key_down {
                if self.alt_down && !self.peek_active {
                    self.peek_active = true;
                    return Some(HookEvent::PeekPressed);
                }
            } else if self.peek_active {
                self.peek_active = false;
                return Some(HookEvent::PeekReleased);
            }
            return None;
        }

        if !is_key_down {
            return None;
        }

        // Pin while peeking (SRS UC-02 Alternative Flow)
        if self.peek_active && vk_code == u32::from(VK_P.0) {
            return Some(HookEvent::PinRequested);
        }

        // Dock / Undock active window: Win + Alt + Left / Right (SRS UC-01 / FR-001)
        if self.win_down && self.alt_down {
            if vk_code == u32::from(VK_RIGHT.0) {
                return Some(HookEvent::DockToggleActive(EdgeSide::Right));
            }
            if vk_code == u32::from(VK_LEFT.0) {
                return Some(HookEvent::DockToggleActive(EdgeSide::Left));
            }
        }

        if vk_code == u32::from(VK_ESCAPE.0) {
            return Some(HookEvent::EscapePressed);
        }

        None
    }
}

struct HookThreadState {
    matcher: HotkeyMatcher,
    sender: SyncSender<HookEvent>,
}

thread_local! {
    static HOOK_STATE: RefCell<Option<HookThreadState>> = const { RefCell::new(None) };
}

/// RAII manager for the dedicated `WH_KEYBOARD_LL` hook thread.
/// Dropping this guard posts `WM_QUIT` and unhooks cleanly via `UnhookWindowsHookEx`.
pub struct PeekHookManager {
    thread_id: u32,
    join_handle: Option<JoinHandle<()>>,
}

impl PeekHookManager {
    /// Starts the low-level keyboard hook on a dedicated Windows message-loop thread.
    /// Returns the RAII manager and a bounded receiver channel for matched [`HookEvent`]s.
    pub fn start(matcher: HotkeyMatcher) -> Result<(Self, Receiver<HookEvent>), AppError> {
        let (event_tx, event_rx) = mpsc::sync_channel::<HookEvent>(64);
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<u32, AppError>>(1);

        let join_handle = thread::Builder::new()
            .name("ued-ll-keyboard-hook".to_string())
            .spawn(move || {
                // SAFETY: `GetCurrentThreadId` has no preconditions.
                let tid = unsafe { GetCurrentThreadId() };

                HOOK_STATE.with(|slot| {
                    *slot.borrow_mut() = Some(HookThreadState {
                        matcher,
                        sender: event_tx,
                    });
                });

                // SAFETY: `low_level_keyboard_proc` is a valid `HOOKPROC` for `WH_KEYBOARD_LL`
                // and does not block; the returned handle is unconditionally unhooked before thread exit.
                let hook_res = unsafe {
                    SetWindowsHookExW(
                        WH_KEYBOARD_LL,
                        Some(low_level_keyboard_proc),
                        HINSTANCE::default(),
                        0,
                    )
                };

                let hook = match hook_res {
                    Ok(h) => h,
                    Err(e) => {
                        let _ = ready_tx.send(Err(AppError::OsError {
                            message: format!("SetWindowsHookExW(WH_KEYBOARD_LL) failed: {e}"),
                        }));
                        HOOK_STATE.with(|slot| {
                            *slot.borrow_mut() = None;
                        });
                        return;
                    }
                };

                let _ = ready_tx.send(Ok(tid));

                let mut msg = MSG::default();
                // SAFETY: Standard Windows message loop; exits cleanly when `WM_QUIT` is posted by `Drop`.
                unsafe {
                    while GetMessageW(&raw mut msg, None, 0, 0).as_bool() {}
                    let _ = UnhookWindowsHookEx(hook);
                }

                HOOK_STATE.with(|slot| {
                    *slot.borrow_mut() = None;
                });
            })
            .map_err(|e| AppError::OsError {
                message: format!("failed to spawn keyboard hook thread: {e}"),
            })?;

        let thread_id = ready_rx
            .recv()
            .map_err(|_| AppError::OsError {
                message: "keyboard hook thread exited before initialization".to_string(),
            })??;

        Ok((
            Self {
                thread_id,
                join_handle: Some(join_handle),
            },
            event_rx,
        ))
    }
}

impl Drop for PeekHookManager {
    fn drop(&mut self) {
        if self.thread_id != 0 {
            // SAFETY: Posting `WM_QUIT` to our own hook thread causes `GetMessageW` to return 0 and unhook.
            unsafe {
                let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
}

unsafe extern "system" fn low_level_keyboard_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if n_code >= 0 {
        let msg = w_param.0 as u32;
        let is_key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_key_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

        if (is_key_down || is_key_up) && l_param.0 != 0 {
            // SAFETY: For `WH_KEYBOARD_LL` with `n_code >= 0`, Windows guarantees `l_param` points to `KBDLLHOOKSTRUCT`.
            let kb = unsafe { &*(l_param.0 as *const KBDLLHOOKSTRUCT) };
            let vk_code = kb.vkCode;

            // Lock-free/non-blocking thread-local lookup + `try_send` (<0.1ms, SRS RISK-03).
            HOOK_STATE.with(|slot| {
                if let Ok(mut guard) = slot.try_borrow_mut() {
                    if let Some(state) = guard.as_mut() {
                        if let Some(event) = state.matcher.process_key(vk_code, is_key_down) {
                            let _ = state.sender.try_send(event);
                        }
                    }
                }
            });
        }
    }

    // SAFETY: Always forward immediately to the next hook in the chain (SRS NFR-05 / RISK-03).
    unsafe { CallNextHookEx(HHOOK::default(), n_code, w_param, l_param) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peek_hold_deduplicates_key_repeats_and_emits_release() {
        let mut matcher = HotkeyMatcher::default();
        let alt = u32::from(VK_LMENU.0);
        let space = u32::from(VK_SPACE.0);

        assert_eq!(matcher.process_key(alt, true), None);
        assert_eq!(matcher.process_key(space, true), Some(HookEvent::PeekPressed));
        // Repeated keydown while holding Space must NOT re-emit PeekPressed
        assert_eq!(matcher.process_key(space, true), None);
        assert_eq!(matcher.process_key(space, true), None);
        // Releasing Space emits PeekReleased
        assert_eq!(matcher.process_key(space, false), Some(HookEvent::PeekReleased));
        // Releasing Alt afterward emits nothing extra
        assert_eq!(matcher.process_key(alt, false), None);
    }

    #[test]
    fn releasing_alt_while_peeking_also_emits_peek_released() {
        let mut matcher = HotkeyMatcher::default();
        let alt = u32::from(VK_LMENU.0);
        let space = u32::from(VK_SPACE.0);

        matcher.process_key(alt, true);
        assert_eq!(matcher.process_key(space, true), Some(HookEvent::PeekPressed));
        assert_eq!(matcher.process_key(alt, false), Some(HookEvent::PeekReleased));
        assert_eq!(matcher.process_key(space, false), None);
    }

    #[test]
    fn pin_and_dock_shortcuts_match_and_normal_keys_are_ignored() {
        let mut matcher = HotkeyMatcher::default();
        let win = u32::from(VK_LWIN.0);
        let alt = u32::from(VK_LMENU.0);
        let space = u32::from(VK_SPACE.0);

        // Normal typing ('A' = 0x41) is completely ignored
        assert_eq!(matcher.process_key(0x41, true), None);
        assert_eq!(matcher.process_key(0x41, false), None);

        // Win + Alt + Right -> DockToggleActive(Right)
        matcher.process_key(win, true);
        matcher.process_key(alt, true);
        assert_eq!(
            matcher.process_key(u32::from(VK_RIGHT.0), true),
            Some(HookEvent::DockToggleActive(EdgeSide::Right))
        );
        assert_eq!(
            matcher.process_key(u32::from(VK_LEFT.0), true),
            Some(HookEvent::DockToggleActive(EdgeSide::Left))
        );
        matcher.process_key(win, false);

        // While peeking, pressing P emits PinRequested
        assert_eq!(matcher.process_key(space, true), Some(HookEvent::PeekPressed));
        assert_eq!(
            matcher.process_key(u32::from(VK_P.0), true),
            Some(HookEvent::PinRequested)
        );
    }
}
