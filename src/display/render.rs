// 屏幕渲染模块
// objc 宏内部使用了旧的 cfg(cargo-clippy)，这里避免无意义警告。
#![allow(unexpected_cfgs)]
use anyhow::Result;
use crate::protocol::{FrameData, FrameEncoding};

/// 屏幕渲染器
pub struct ScreenRenderer {
    #[cfg(target_os = "macos")]
    image_view: cocoa::base::id,
}

impl ScreenRenderer {
    /// 创建新的屏幕渲染器
    #[cfg(target_os = "macos")]
    pub fn new(image_view: cocoa::base::id) -> Self {
        Self { image_view }
    }

    /// 创建新的屏幕渲染器（非 macOS）
    #[cfg(not(target_os = "macos"))]
    pub fn new() -> Self {
        Self {}
    }

    /// 渲染帧数据
    #[cfg(target_os = "macos")]
    pub fn render_frame(&self, frame: &FrameData) -> Result<()> {
        use cocoa::base::id;
        use cocoa::foundation::NSSize;
        use core_graphics::color_space::CGColorSpace;
        use core_graphics::data_provider::CGDataProvider;
        use core_graphics::image::{CGImage, CGImageAlphaInfo, CGImageByteOrderInfo};
        use foreign_types::ForeignType;
        use objc::{class, msg_send, sel, sel_impl};
        use std::sync::Arc;

        match frame.encoding {
            FrameEncoding::RawBgra => {
                let bitmap_info = (CGImageAlphaInfo::CGImageAlphaPremultipliedFirst as u32)
                    | (CGImageByteOrderInfo::CGImageByteOrder32Little as u32);

                let buffer = Arc::new(frame.data.clone());
                let provider = CGDataProvider::from_buffer(buffer);
                let color_space = CGColorSpace::create_device_rgb();
                let cg_image = CGImage::new(
                    frame.width as usize,
                    frame.height as usize,
                    frame.bits_per_component as usize,
                    frame.bits_per_pixel as usize,
                    frame.bytes_per_row as usize,
                    &color_space,
                    bitmap_info,
                    &provider,
                    true,
                    0,
                );

                unsafe {
                    let ns_image: id = msg_send![class!(NSImage), alloc];
                    let ns_size = NSSize::new(frame.width as f64, frame.height as f64);
                    let ns_image: id =
                        msg_send![ns_image, initWithCGImage:cg_image.as_ptr() size:ns_size];
                    let _: () = msg_send![self.image_view, setImage: ns_image];
                    let _: () = msg_send![ns_image, release];
                }
            }
            FrameEncoding::Jpeg => unsafe {
                let ns_data: id = msg_send![class!(NSData), dataWithBytes:frame.data.as_ptr() length:frame.data.len()];
                let ns_image: id = msg_send![class!(NSImage), alloc];
                let ns_image: id = msg_send![ns_image, initWithData: ns_data];
                let _: () = msg_send![self.image_view, setImage: ns_image];
                let _: () = msg_send![ns_image, release];
            },
        }

        Ok(())
    }

    /// 渲染帧数据（非 macOS）
    #[cfg(not(target_os = "macos"))]
    pub fn render_frame(&self, _frame: &FrameData) -> Result<()> {
        anyhow::bail!("Screen rendering only supported on macOS")
    }
}
