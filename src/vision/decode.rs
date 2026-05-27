//! WIC JPEG 解码 + COM 初始化。

use crate::error::{AppError, Result};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat24bppRGB, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::SHCreateMemStream;

/// 行优先 24bpp RGB 内存图像。
pub struct RgbImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl RgbImage {
    pub fn get_pixel(&self, x: u32, y: u32) -> (u8, u8, u8) {
        let idx = ((y * self.width + x) * 3) as usize;
        (self.pixels[idx], self.pixels[idx + 1], self.pixels[idx + 2])
    }

    pub fn solid(color: (u8, u8, u8), width: u32, height: u32) -> Self {
        let pixel = [color.0, color.1, color.2];
        let mut pixels = Vec::with_capacity((width * height * 3) as usize);
        for _ in 0..(width * height) {
            pixels.extend_from_slice(&pixel);
        }
        Self {
            width,
            height,
            pixels,
        }
    }
}

pub fn decode_jpeg(bytes: &[u8]) -> Result<RgbImage> {
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| AppError::msg(format!("WIC factory: {e}")))?;

        let stream = SHCreateMemStream(Some(bytes))
            .ok_or_else(|| AppError::msg("SHCreateMemStream failed"))?;

        let decoder = factory
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)
            .map_err(|e| AppError::msg(format!("WIC decoder: {e}")))?;

        let frame = decoder
            .GetFrame(0)
            .map_err(|e| AppError::msg(format!("WIC frame: {e}")))?;

        let mut width = 0u32;
        let mut height = 0u32;
        frame
            .GetSize(&mut width, &mut height)
            .map_err(|e| AppError::msg(format!("WIC size: {e}")))?;

        if width == 0 || height == 0 {
            return Err(AppError::msg("empty image"));
        }

        let converter = factory
            .CreateFormatConverter()
            .map_err(|e| AppError::msg(format!("WIC converter: {e}")))?;

        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat24bppRGB,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .map_err(|e| AppError::msg(format!("WIC convert: {e}")))?;

        let stride = width * 3;
        let size = (stride * height) as usize;
        let mut pixels = vec![0u8; size];

        converter
            .CopyPixels(std::ptr::null(), stride, &mut pixels)
            .map_err(|e| AppError::msg(format!("WIC copy: {e}")))?;

        Ok(RgbImage {
            width,
            height,
            pixels,
        })
    }
}

pub fn init_com() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}
