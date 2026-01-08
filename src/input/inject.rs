// 事件注入模块（被控端）
use crate::protocol::{RemoteEvent, KeyboardEvent, MouseEvent};
use anyhow::Result;

/// 事件注入器
pub struct EventInjector;

impl EventInjector {
    /// 创建新的事件注入器
    pub fn new() -> Self {
        Self
    }

    /// 注入事件
    pub fn inject(&self, event: &RemoteEvent) -> Result<()> {
        match event {
            RemoteEvent::Keyboard(key_event) => self.inject_keyboard(key_event)?,
            RemoteEvent::MouseEvent(mouse_event) => self.inject_mouse(mouse_event)?,
            _ => {}
        }
        Ok(())
    }

    /// 注入键盘事件
    #[cfg(target_os = "macos")]
    fn inject_keyboard(&self, event: &KeyboardEvent) -> Result<()> {
        use core_graphics::event::{
            CGEvent, CGEventTapLocation, CGKeyCode, CGEventFlags,
        };
        use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};

        let tap_location = CGEventTapLocation::HID;
        let keycode = event.keycode as CGKeyCode;
        let event_source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
            .map_err(|_| anyhow::anyhow!("Failed to create event source"))?;

            // 处理修饰键
            let mut flags = CGEventFlags::default();
            if event.modifiers.shift {
                flags |= CGEventFlags::CGEventFlagShift;
            }
            if event.modifiers.ctrl {
                flags |= CGEventFlags::CGEventFlagControl;
            }
            if event.modifiers.alt {
                flags |= CGEventFlags::CGEventFlagAlternate;
            }
            if event.modifiers.meta {
                flags |= CGEventFlags::CGEventFlagCommand;
            }

            // 创建键盘事件
            let key_event = CGEvent::new_keyboard_event(event_source, keycode, event.pressed)
                .map_err(|_| anyhow::anyhow!("Failed to create keyboard event"))?;

            // 设置修饰键
            key_event.set_flags(flags);

            // 发送事件
        key_event.post(tap_location);

        Ok(())
    }

    /// 注入鼠标事件
    #[cfg(target_os = "macos")]
    fn inject_mouse(&self, event: &MouseEvent) -> Result<()> {
        use core_graphics::event::{
            CGEvent, CGEventTapLocation, CGEventType, CGMouseButton, EventField,
        };
        use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
        use core_graphics::geometry::CGPoint;

        let tap_location = CGEventTapLocation::HID;
        let event_source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
            .map_err(|_| anyhow::anyhow!("Failed to create event source"))?;

        match event {
            MouseEvent::Move { x, y } => {
                let point = CGPoint { x: *x, y: *y };
                let mouse_event = CGEvent::new_mouse_event(
                    event_source,
                    CGEventType::MouseMoved,
                    point,
                    CGMouseButton::Left,
                )
                .map_err(|_| anyhow::anyhow!("Failed to create mouse event"))?;
                mouse_event.post(tap_location);
            }
            MouseEvent::Button { button, pressed } => {
                let (event_type, mouse_button) = match button {
                    0 => (
                        if *pressed { CGEventType::LeftMouseDown } else { CGEventType::LeftMouseUp },
                        CGMouseButton::Left,
                    ),
                    1 => (
                        if *pressed { CGEventType::RightMouseDown } else { CGEventType::RightMouseUp },
                        CGMouseButton::Right,
                    ),
                    2 => (
                        if *pressed { CGEventType::OtherMouseDown } else { CGEventType::OtherMouseUp },
                        CGMouseButton::Center,
                    ),
                    _ => (
                        if *pressed { CGEventType::LeftMouseDown } else { CGEventType::LeftMouseUp },
                        CGMouseButton::Left,
                    ),
                };

                let mouse_event = CGEvent::new_mouse_event(
                    event_source,
                    event_type,
                    CGPoint { x: 0.0, y: 0.0 },
                    mouse_button,
                )
                .map_err(|_| anyhow::anyhow!("Failed to create mouse event"))?;
                mouse_event.post(tap_location);
            }
            MouseEvent::Scroll { delta_x, delta_y } => {
                // 创建滚动事件
                let scroll_event = CGEvent::new(event_source)
                    .map_err(|_| anyhow::anyhow!("Failed to create scroll event"))?;
                scroll_event.set_type(CGEventType::ScrollWheel);
                scroll_event.set_double_value_field(
                    EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_2,
                    *delta_x,
                );
                scroll_event.set_double_value_field(
                    EventField::SCROLL_WHEEL_EVENT_FIXED_POINT_DELTA_AXIS_1,
                    *delta_y,
                );
                scroll_event.post(tap_location);
            }
        }

        Ok(())
    }

    /// 注入键盘事件（非 macOS）
    #[cfg(not(target_os = "macos"))]
    fn inject_keyboard(&self, _event: &KeyboardEvent) -> Result<()> {
        anyhow::bail!("Keyboard injection only supported on macOS")
    }

    /// 注入鼠标事件（非 macOS）
    #[cfg(not(target_os = "macos"))]
    fn inject_mouse(&self, _event: &MouseEvent) -> Result<()> {
        anyhow::bail!("Mouse injection only supported on macOS")
    }
}
