use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub struct FullscreenCursorTracker {
    running: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl FullscreenCursorTracker {
    pub fn new() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            handle: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn start(&mut self, hwnd: isize, on_active: Arc<dyn Fn() + Send + Sync + 'static>) {
        self.stop();

        if hwnd == 0 {
            return;
        }

        self.running.store(true, Ordering::SeqCst);
        let running_flag = Arc::clone(&self.running);

        let handle = std::thread::spawn(move || {
            let mut last_x = -1;
            let mut last_y = -1;

            #[cfg(windows)]
            use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
            #[cfg(windows)]
            use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect, IsWindow};

            while running_flag.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(100));

                if !running_flag.load(Ordering::Relaxed) {
                    break;
                }

                #[cfg(windows)]
                unsafe {
                    let target_hwnd = hwnd as HWND;
                    if IsWindow(target_hwnd) == 0 {
                        break;
                    }

                    let mut pt = POINT { x: 0, y: 0 };
                    if GetCursorPos(&mut pt) != 0 {
                        if pt.x != last_x || pt.y != last_y {
                            last_x = pt.x;
                            last_y = pt.y;

                            let mut rect = RECT {
                                left: 0,
                                top: 0,
                                right: 0,
                                bottom: 0,
                            };
                            if GetWindowRect(target_hwnd, &mut rect) != 0 {
                                let is_inside = pt.x >= (rect.left - 20)
                                    && pt.x <= (rect.right + 20)
                                    && pt.y >= (rect.top - 20)
                                    && pt.y <= (rect.bottom + 20);

                                if is_inside {
                                    on_active();
                                }
                            }
                        }
                    }
                }
            }
        });

        self.handle = Some(handle);
    }

    pub fn stop(&mut self) {
        if self.running.swap(false, Ordering::SeqCst) {
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }
}

impl Default for FullscreenCursorTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for FullscreenCursorTracker {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracker_starts_and_stops_cleanly() {
        let mut tracker = FullscreenCursorTracker::new();
        assert!(!tracker.is_running());

        let callback_called = Arc::new(AtomicBool::new(false));
        let cb = Arc::clone(&callback_called);
        tracker.start(12345, Arc::new(move || {
            cb.store(true, Ordering::Relaxed);
        }));

        assert!(tracker.is_running());
        tracker.stop();
        assert!(!tracker.is_running());
    }
}

