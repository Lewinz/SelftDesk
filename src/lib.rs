// SelftDesk - 桌面远程控制库
// objc 宏内部使用了旧的 cfg(cargo-clippy)，全局抑制该类警告。
#![allow(unexpected_cfgs)]
pub mod protocol;
pub mod input;
pub mod network;
pub mod display;
pub mod ui;
