// 事件捕获模块（控制端）
use crate::protocol::{RemoteEvent, KeyboardEvent, MouseEvent, Modifiers};
use anyhow::Result;
use std::sync::{mpsc, Arc, atomic::{AtomicBool, Ordering}};
use tracing::info;

/// 退出快捷键 (Command+Option+Escape)
const EXIT_KEYCODE: u32 = 53; // Escape key
const EXIT_MODIFIER_CMD: bool = true;
const EXIT_MODIFIER_OPTION: bool = true;

/// 事件捕获器
pub struct EventCapture {
    event_tx: mpsc::Sender<RemoteEvent>,
    running: Arc<AtomicBool>,
}

impl EventCapture {
    /// 创建新的事件捕获器
    pub fn new() -> Result<(Self, mpsc::Receiver<RemoteEvent>)> {
        let (event_tx, event_rx) = mpsc::channel();
        let running = Arc::new(AtomicBool::new(false));

        Ok((
            Self { event_tx, running },
            event_rx,
        ))
    }

    /// 开始捕获事件
    pub fn start(&self) -> Result<()> {
        self.running.store(true, Ordering::SeqCst);

        #[cfg(target_os = "macos")]
        {
            let event_tx = self.event_tx.clone();
            let running = self.running.clone();
            std::thread::spawn(move || {
                let capture = EventCapture { event_tx, running };
                if let Err(err) = capture.start_macos_capture() {
                    tracing::error!("Event capture error: {}", err);
                }
            });
        }

        Ok(())
    }

    #[cfg(target_os = "macos")]
    fn start_macos_capture(&self) -> Result<()> {
        use core_graphics::event::{
            CGEventTap, CGEventTapLocation, CGEventTapPlacement, CGEventTapOptions,
            CGEventType, EventField,
        };
        use core_foundation::runloop::{CFRunLoop, CFRunLoopRunInMode, kCFRunLoopDefaultMode};

        // 定义要捕获的事件类型
        let events_of_interest = vec![
            CGEventType::KeyDown,
            CGEventType::KeyUp,
            CGEventType::MouseMoved,
            CGEventType::LeftMouseDragged,
            CGEventType::RightMouseDragged,
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
            CGEventType::RightMouseDown,
            CGEventType::RightMouseUp,
            CGEventType::ScrollWheel,
        ];

        let event_tx = self.event_tx.clone();
        let running = self.running.clone();

        let tap = CGEventTap::new(
            CGEventTapLocation::HID,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::Default,
            events_of_interest,
            move |_proxy, event_type, event| {
                if !running.load(Ordering::SeqCst) {
                    return Some(event.clone());
                }

                match event_type {
                    CGEventType::KeyDown | CGEventType::KeyUp => {
                        let keycode =
                            event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u32;

                        let flags = event.get_flags();
                        let modifiers = Modifiers {
                            shift: flags.contains(core_graphics::event::CGEventFlags::CGEventFlagShift),
                            ctrl: flags.contains(core_graphics::event::CGEventFlags::CGEventFlagControl),
                            alt: flags.contains(core_graphics::event::CGEventFlags::CGEventFlagAlternate),
                            meta: flags.contains(core_graphics::event::CGEventFlags::CGEventFlagCommand),
                        };

                        let pressed = matches!(event_type, CGEventType::KeyDown);
                        if EventCapture::is_exit_shortcut(keycode, &modifiers) && pressed {
                            info!("Exit shortcut detected, stopping capture...");
                            running.store(false, Ordering::SeqCst);
                            return Some(event.clone());
                        }

                        let key_event = RemoteEvent::Keyboard(KeyboardEvent {
                            keycode,
                            pressed,
                            modifiers,
                        });

                        let _ = event_tx.send(key_event);
                    }
                    CGEventType::MouseMoved
                    | CGEventType::LeftMouseDragged
                    | CGEventType::RightMouseDragged => {
                        let location = event.location();
                        let mouse_event = RemoteEvent::MouseEvent(MouseEvent::Move {
                            x: location.x,
                            y: location.y,
                        });
                        let _ = event_tx.send(mouse_event);
                    }
                    CGEventType::LeftMouseDown
                    | CGEventType::LeftMouseUp
                    | CGEventType::RightMouseDown
                    | CGEventType::RightMouseUp => {
                        let button = match event_type {
                            CGEventType::LeftMouseDown | CGEventType::LeftMouseUp => 0,
                            CGEventType::RightMouseDown | CGEventType::RightMouseUp => 1,
                            _ => 0,
                        };
                        let pressed = matches!(event_type, CGEventType::LeftMouseDown | CGEventType::RightMouseDown);
                        let mouse_event = RemoteEvent::MouseEvent(MouseEvent::Button { button, pressed });
                        let _ = event_tx.send(mouse_event);
                    }
                    CGEventType::ScrollWheel => {
                        let delta_x =
                            event.get_double_value_field(EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_2);
                        let delta_y =
                            event.get_double_value_field(EventField::SCROLL_WHEEL_EVENT_FIXED_POINT_DELTA_AXIS_1);
                        let mouse_event = RemoteEvent::MouseEvent(MouseEvent::Scroll { delta_x, delta_y });
                        let _ = event_tx.send(mouse_event);
                    }
                    _ => {}
                }

                Some(event.clone())
            },
        )
        .map_err(|_| anyhow::anyhow!("Failed to create event tap. Make sure Accessibility permissions are granted."))?;

        let run_loop_source = tap
            .mach_port
            .create_runloop_source(0)
            .map_err(|_| anyhow::anyhow!("Failed to create run loop source"))?;

        let run_loop = CFRunLoop::get_current();
        unsafe {
            run_loop.add_source(&run_loop_source, kCFRunLoopDefaultMode);
        }

        info!("Event capture started. Press Command+Option+Escape to exit.");

        while self.running.load(Ordering::SeqCst) {
            unsafe {
                CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.1, 0);
            }
        }

        Ok(())
    }

    /// 检查是否是退出快捷键
    fn is_exit_shortcut(keycode: u32, modifiers: &Modifiers) -> bool {
        keycode == EXIT_KEYCODE
            && modifiers.meta == EXIT_MODIFIER_CMD
            && modifiers.alt == EXIT_MODIFIER_OPTION
    }

    /// 停止捕获事件
    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

 
