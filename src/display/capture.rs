// 屏幕捕获模块
use anyhow::Result;
use crate::protocol::{FrameData, FrameEncoding};

/// 屏幕捕获器
pub struct ScreenCapture;

impl ScreenCapture {
    /// 创建新的屏幕捕获器
    pub fn new() -> Self {
        Self
    }

    /// 捕获屏幕
    #[cfg(target_os = "macos")]
    pub fn capture_screen(&self) -> Result<FrameData> {
        self.capture_screen_scaled(None)
    }

    /// 捕获屏幕并缩放
    #[cfg(target_os = "macos")]
    pub fn capture_screen_scaled(&self, target: Option<(u32, u32)>) -> Result<FrameData> {
        use core_graphics::color_space::CGColorSpace;
        use core_graphics::context::{CGContext, CGInterpolationQuality};
        use core_graphics::display::CGDisplay;
        use core_graphics::geometry::CGRect;
        use core_graphics::image::{CGImageAlphaInfo, CGImageByteOrderInfo};

        unsafe {
            let display = CGDisplay::main();
            let image = display.image().ok_or_else(|| anyhow::anyhow!("Failed to capture screen"))?;
            let width = image.width();
            let height = image.height();
            let bits_per_component = image.bits_per_component();
            let bits_per_pixel = image.bits_per_pixel();
            let bytes_per_row = image.bytes_per_row();

            if let Some((target_w, target_h)) = target {
                if target_w > 0 && target_h > 0 {
                    let scale_w = target_w as f64 / width as f64;
                    let scale_h = target_h as f64 / height as f64;
                    let scale = scale_w.min(scale_h).min(1.0);

                    if scale < 0.999 {
                        let new_width = (width as f64 * scale).round().max(1.0) as usize;
                        let new_height = (height as f64 * scale).round().max(1.0) as usize;
                        let new_bytes_per_row = new_width * 4;
                        let color_space = CGColorSpace::create_device_rgb();
                        let bitmap_info = (CGImageAlphaInfo::CGImageAlphaPremultipliedFirst as u32)
                            | (CGImageByteOrderInfo::CGImageByteOrder32Little as u32);

                        let mut ctx = CGContext::create_bitmap_context(
                            None,
                            new_width,
                            new_height,
                            8,
                            new_bytes_per_row,
                            &color_space,
                            bitmap_info,
                        );
                        ctx.set_interpolation_quality(CGInterpolationQuality::CGInterpolationQualityHigh);

                        let rect = CGRect::new(
                            &core_graphics::geometry::CGPoint { x: 0.0, y: 0.0 },
                            &core_graphics::geometry::CGSize {
                                width: new_width as f64,
                                height: new_height as f64,
                            },
                        );
                        ctx.draw_image(rect, &image);

                        let data = ctx.data().to_vec();
                        return Ok(FrameData {
                            width: new_width as u32,
                            height: new_height as u32,
                            bytes_per_row: new_bytes_per_row as u32,
                            bits_per_component: 8,
                            bits_per_pixel: 32,
                            data,
                            encoding: FrameEncoding::RawBgra,
                        });
                    }
                }
            }

            // 获取原始像素数据
            let data = image.data();
            let data_ptr = data.as_ptr() as *const u8;
            let len = height as usize * bytes_per_row as usize;

            let mut pixel_data = Vec::with_capacity(len);
            pixel_data.extend_from_slice(std::slice::from_raw_parts(data_ptr, len));

            // TODO: 添加压缩
            Ok(FrameData {
                width: width as u32,
                height: height as u32,
                bytes_per_row: bytes_per_row as u32,
                bits_per_component: bits_per_component as u32,
                bits_per_pixel: bits_per_pixel as u32,
                data: pixel_data,
                encoding: FrameEncoding::RawBgra,
            })
        }
    }

    /// 捕获屏幕（非 macOS）
    #[cfg(not(target_os = "macos"))]
    pub fn capture_screen(&self) -> Result<FrameData> {
        anyhow::bail!("Screen capture only supported on macOS")
    }

    /// 压缩为 JPEG（仅 macOS）
    #[cfg(target_os = "macos")]
    pub fn encode_jpeg(&self, frame: &FrameData, quality: f32) -> Result<FrameData> {
        if matches!(frame.encoding, FrameEncoding::Jpeg) {
            return Ok(frame.clone());
        }

        let quality = quality.clamp(0.1, 1.0);
        let jpeg_data = encode_jpeg_from_raw(frame, quality)?;

        Ok(FrameData {
            width: frame.width,
            height: frame.height,
            bytes_per_row: 0,
            bits_per_component: 0,
            bits_per_pixel: 0,
            data: jpeg_data,
            encoding: FrameEncoding::Jpeg,
        })
    }
}

#[cfg(target_os = "macos")]
fn encode_jpeg_from_raw(frame: &FrameData, quality: f32) -> Result<Vec<u8>> {
    use core_foundation::base::TCFType;
    use core_foundation::dictionary::CFDictionary;
    use core_foundation::number::CFNumber;
    use core_foundation::string::CFString;
    use core_foundation_sys::base::{kCFAllocatorDefault, CFRelease};
    use core_foundation_sys::data::{CFDataCreateMutable, CFDataGetBytePtr, CFDataGetLength};
    use core_foundation_sys::dictionary::CFDictionaryRef;
    use core_foundation_sys::string::CFStringRef;
    use core_graphics::color_space::CGColorSpace;
    use core_graphics::data_provider::CGDataProvider;
    use core_graphics::image::{CGImage, CGImageAlphaInfo, CGImageByteOrderInfo};
    use foreign_types::ForeignType;
    use std::os::raw::c_void;
    use std::sync::Arc;

    #[link(name = "ImageIO", kind = "framework")]
    extern "C" {
        fn CGImageDestinationCreateWithData(
            data: *mut c_void,
            type_identifier: CFStringRef,
            count: usize,
            options: CFDictionaryRef,
        ) -> *mut c_void;
        fn CGImageDestinationAddImage(
            dest: *mut c_void,
            image: *mut c_void,
            properties: CFDictionaryRef,
        );
        fn CGImageDestinationFinalize(dest: *mut c_void) -> bool;
        static kCGImageDestinationLossyCompressionQuality: CFStringRef;
    }


    let buffer = Arc::new(frame.data.clone());
    let provider = CGDataProvider::from_buffer(buffer);
    let color_space = CGColorSpace::create_device_rgb();
    let bitmap_info = (CGImageAlphaInfo::CGImageAlphaPremultipliedFirst as u32)
        | (CGImageByteOrderInfo::CGImageByteOrder32Little as u32);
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
        let data = CFDataCreateMutable(kCFAllocatorDefault, 0);
        if data.is_null() {
            anyhow::bail!("Failed to create mutable data");
        }

        let quality_key = CFString::wrap_under_get_rule(kCGImageDestinationLossyCompressionQuality);
        let quality_value = CFNumber::from(quality as f32);
        let properties = CFDictionary::from_CFType_pairs(&[(quality_key, quality_value)]);

        let jpeg_type = CFString::new("public.jpeg");
        let dest = CGImageDestinationCreateWithData(
            data as *mut c_void,
            jpeg_type.as_concrete_TypeRef(),
            1,
            std::ptr::null(),
        );
        if dest.is_null() {
            CFRelease(data as *mut c_void);
            anyhow::bail!("Failed to create image destination");
        }

        CGImageDestinationAddImage(dest, cg_image.as_ptr() as *mut c_void, properties.as_concrete_TypeRef());
        let ok = CGImageDestinationFinalize(dest);
        CFRelease(dest);

        if !ok {
            CFRelease(data as *mut c_void);
            anyhow::bail!("Failed to finalize JPEG destination");
        }

        let len = CFDataGetLength(data) as usize;
        let ptr = CFDataGetBytePtr(data);
        if ptr.is_null() {
            CFRelease(data as *mut c_void);
            anyhow::bail!("Failed to read JPEG data");
        }

        let slice = std::slice::from_raw_parts(ptr, len);
        let mut out = Vec::with_capacity(len);
        out.extend_from_slice(slice);
        CFRelease(data as *mut c_void);
        Ok(out)
    }
}
