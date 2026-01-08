// 通信协议定义
use serde::{Deserialize, Serialize};

/// 事件消息类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RemoteEvent {
    /// 键盘事件
    Keyboard(KeyboardEvent),
    /// 鼠标事件
    MouseEvent(MouseEvent),
    /// 控制命令
    Control(ControlEvent),
}

/// 数据包
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Packet {
    /// 输入事件
    Input(RemoteEvent),
    /// 屏幕帧
    Frame(FrameData),
}

/// 键盘事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardEvent {
    pub keycode: u32,
    pub pressed: bool,
    pub modifiers: Modifiers,
}

/// 修饰键状态
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,  // Command/Windows键
}

/// 鼠标事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MouseEvent {
    Move { x: f64, y: f64 },
    Button { button: u32, pressed: bool },
    Scroll { delta_x: f64, delta_y: f64 },
}

/// 控制事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ControlEvent {
    Ping,
    Pong,
    Disconnect,
    Resize { width: u32, height: u32 },
    Quality { quality: f32 },
}

/// 屏幕帧数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameData {
    pub width: u32,
    pub height: u32,
    pub bytes_per_row: u32,
    pub bits_per_component: u32,
    pub bits_per_pixel: u32,
    pub data: Vec<u8>,  // 原始像素数据（当前未压缩）
    pub encoding: FrameEncoding,
}

/// 帧编码格式
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FrameEncoding {
    RawBgra,
    Jpeg,
}
