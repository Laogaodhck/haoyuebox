//! 文本栅格化（Windows GDI）：把中文文本渲染成带 alpha 的位图。
//!
//! 用于批量水印与文档水印：先用白色在黑色 DIB 上绘制文本，取亮度作为
//! alpha（天然抗锯齿），再按需要的颜色着色。

use image::RgbaImage;

#[cfg(windows)]
pub fn render_text(text: &str, px: u32, bold: bool) -> Option<RgbaImage> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject,
        GetTextExtentPoint32W, SelectObject, SetBkMode, SetTextColor, TextOutW, BITMAPINFO, BI_RGB,
        CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, FW_BOLD, FW_NORMAL,
        HDC, OUT_DEFAULT_PRECIS, PROOF_QUALITY, TRANSPARENT,
    };

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    let text_w = wide(text);
    let face = wide("Microsoft YaHei");
    let height = px as i32;
    unsafe {
        let font = CreateFontW(
            height,
            0,
            0,
            0,
            if bold {
                FW_BOLD as i32
            } else {
                FW_NORMAL as i32
            },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            PROOF_QUALITY as u32,
            DEFAULT_PITCH as u32,
            face.as_ptr(),
        );
        if font.is_null() {
            return None;
        }
        let dc: HDC = CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() {
            let _ = DeleteObject(font);
            return None;
        }
        let _ = SelectObject(dc, font);

        // 先测量文本尺寸
        let mut size = windows_sys::Win32::Foundation::SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(dc, text_w.as_ptr(), text.len() as i32, &mut size);
        let w = (size.cx + 8).max(1) as u32;
        let h = (size.cy + px as i32 / 3).max(1) as u32;

        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize =
            std::mem::size_of::<windows_sys::Win32::Graphics::Gdi::BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w as i32;
        info.bmiHeader.biHeight = -(h as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(
            dc,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        if dib.is_null() || bits.is_null() {
            let _ = DeleteObject(font);
            let _ = DeleteDC(dc);
            return None;
        }
        let _ = SelectObject(dc, dib);
        // 清空为黑色
        std::ptr::write_bytes(bits as *mut u8, 0, (w * h * 4) as usize);

        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x00FF_FFFF); // 白色
        TextOutW(
            dc,
            4,
            (px as i32 / 6).max(1),
            text_w.as_ptr(),
            text.len() as i32,
        );

        let buffer = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
        let mut out = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                let b = buffer[idx];
                let g = buffer[idx + 1];
                let r = buffer[idx + 2];
                let alpha = r.max(g).max(b);
                out.put_pixel(x, y, image::Rgba([255, 255, 255, alpha]));
            }
        }

        let _ = DeleteObject(dib);
        let _ = DeleteObject(font);
        let _ = DeleteDC(dc);
        Some(out)
    }
}

#[cfg(not(windows))]
pub fn render_text(_text: &str, _px: u32, _bold: bool) -> Option<RgbaImage> {
    None
}

/// 测量一段文本在指定字号下的像素宽度（用于纯文本打印的折行）。
#[cfg(windows)]
pub fn measure_text(text: &str, px: u32) -> u32 {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateFontW, DeleteDC, DeleteObject, GetTextExtentPoint32W,
        SelectObject, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, FW_NORMAL, HDC,
        OUT_DEFAULT_PRECIS, PROOF_QUALITY,
    };

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }
    if text.is_empty() {
        return 0;
    }
    let face = wide("Microsoft YaHei");
    let text_w = wide(text);
    let chars = text.encode_utf16().count() as i32;
    unsafe {
        let font = CreateFontW(
            px as i32,
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            PROOF_QUALITY as u32,
            DEFAULT_PITCH as u32,
            face.as_ptr(),
        );
        if font.is_null() {
            return 0;
        }
        let dc: HDC = CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() {
            let _ = DeleteObject(font);
            return 0;
        }
        let _ = SelectObject(dc, font);
        let mut size = windows_sys::Win32::Foundation::SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(dc, text_w.as_ptr(), chars, &mut size);
        let _ = DeleteObject(font);
        let _ = DeleteDC(dc);
        size.cx.max(0) as u32
    }
}

#[cfg(not(windows))]
pub fn measure_text(text: &str, px: u32) -> u32 {
    // 非 Windows 下按「中文 1em、其它 0.55em」粗估
    text.chars()
        .map(|c| {
            if (c as u32) > 0x2E80 {
                px
            } else {
                (px as f32 * 0.55) as u32
            }
        })
        .sum()
}

/// 把白色文本位图按目标颜色着色。
pub fn tint(mask: &RgbaImage, color: [u8; 3], opacity: f32) -> RgbaImage {
    let mut out = mask.clone();
    let k = opacity.clamp(0.0, 1.0);
    for px in out.pixels_mut() {
        px[0] = color[0];
        px[1] = color[1];
        px[2] = color[2];
        px[3] = (px[3] as f32 * k).round() as u8;
    }
    out
}

/// 顺时针旋转 90°（用于竖排水印）。
pub fn rotate90(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(h, w);
    for y in 0..h {
        for x in 0..w {
            out.put_pixel(h - 1 - y, x, *img.get_pixel(x, y));
        }
    }
    out
}
