//! Windows 打印：GDI 静默打印（无弹窗、按图片自带 DPI 定尺寸）。
//!
//! 所有绘制走 `StretchDIBits`，直接把内存位图送打印机，因此不需要
//! 临时文件、不依赖浏览器打印对话框。

#[cfg(windows)]
mod imp {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    use image::RgbaImage;
    use windows_sys::Win32::Graphics::Gdi::{
        CreateDCW, DeleteDC, GetDeviceCaps, StretchDIBits, BITMAPINFO, BI_RGB, DEVMODEW,
        DIB_RGB_COLORS, DM_DUPLEX, DM_IN_BUFFER, DM_OUT_BUFFER, HDC, LOGPIXELSX, LOGPIXELSY,
        SRCCOPY,
    };
    use windows_sys::Win32::Graphics::Printing::{
        ClosePrinter, DocumentPropertiesW, EnumPrintersW, GetDefaultPrinterW, OpenPrinterW,
        PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_HANDLE, PRINTER_INFO_4W,
    };
    use windows_sys::Win32::Storage::Xps::{EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};

    /// 单双面设置。
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Duplex {
        /// 单面
        #[default]
        Simplex,
        /// 双面（长边翻转，常规书籍式）
        LongEdge,
        /// 双面（短边翻转，台历式）
        ShortEdge,
    }

    impl Duplex {
        pub fn labels() -> &'static [&'static str] {
            &["单面", "双面（长边翻转）", "双面（短边翻转）"]
        }
        pub fn from_index(i: usize) -> Duplex {
            match i {
                1 => Duplex::LongEdge,
                2 => Duplex::ShortEdge,
                _ => Duplex::Simplex,
            }
        }
        fn dm_value(self) -> i16 {
            match self {
                Duplex::Simplex => 1,
                Duplex::LongEdge => 2,
                Duplex::ShortEdge => 3,
            }
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    /// 枚举本机与已连接的网络打印机。
    pub fn printers() -> Vec<String> {
        let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
        let mut needed = 0u32;
        let mut returned = 0u32;
        unsafe {
            EnumPrintersW(
                flags,
                std::ptr::null(),
                4,
                std::ptr::null_mut(),
                0,
                &mut needed,
                &mut returned,
            );
        }
        if needed == 0 {
            return Vec::new();
        }
        // 用 usize 分配，保证 PRINTER_INFO_4W 的对齐要求
        let words = (needed as usize).div_ceil(std::mem::size_of::<usize>());
        let mut buf = vec![0usize; words];
        let ok = unsafe {
            EnumPrintersW(
                flags,
                std::ptr::null(),
                4,
                buf.as_mut_ptr() as *mut u8,
                needed,
                &mut needed,
                &mut returned,
            )
        };
        if ok == 0 {
            return Vec::new();
        }
        let infos = unsafe {
            std::slice::from_raw_parts(buf.as_ptr() as *const PRINTER_INFO_4W, returned as usize)
        };
        infos
            .iter()
            .filter_map(|info| {
                if info.pPrinterName.is_null() {
                    return None;
                }
                unsafe { pcwstr_to_string(info.pPrinterName) }
            })
            .collect()
    }

    unsafe fn pcwstr_to_string(ptr: *const u16) -> Option<String> {
        if ptr.is_null() {
            return None;
        }
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
            if len > 512 {
                break;
            }
        }
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(
            ptr, len,
        )))
    }

    /// 静默打印一张图片（单面）：按 300DPI 换算物理尺寸，铺满该尺寸的可打印区域。
    pub fn print_image(img: &RgbaImage, printer: &str, copies: u32) -> Result<(), String> {
        print_image_ex(img, printer, copies, Duplex::Simplex)
    }

    /// 静默打印一张图片，可指定单双面。
    ///
    /// 双面通过打印机 DEVMODE 的 `dmDuplex` 传递；取不到 DEVMODE 或驱动不接受时
    /// 自动回退单面，不阻断打印。
    pub fn print_image_ex(
        img: &RgbaImage,
        printer: &str,
        copies: u32,
        duplex: Duplex,
    ) -> Result<(), String> {
        print_images(std::slice::from_ref(img), printer, copies, duplex)
    }

    /// 把多张图片作为一个打印任务连续输出（合并打印：同一 StartDoc 内逐页提交）。
    pub fn print_images(
        images: &[RgbaImage],
        printer: &str,
        copies: u32,
        duplex: Duplex,
    ) -> Result<(), String> {
        if printer.is_empty() {
            return Err("没有可用打印机".to_owned());
        }
        if images.is_empty() {
            return Err("没有可打印的内容".to_owned());
        }
        let driver = wide("WINSPOOL");
        let device = wide(printer);
        let devmode = build_devmode(printer, duplex);
        let hdc: HDC = unsafe {
            CreateDCW(
                driver.as_ptr(),
                device.as_ptr(),
                std::ptr::null(),
                devmode
                    .as_ref()
                    .map(|b| b.as_ptr() as *const DEVMODEW)
                    .unwrap_or(std::ptr::null()),
            )
        };
        if hdc.is_null() {
            return Err(format!("无法连接打印机：{printer}"));
        }
        let result = unsafe { draw_pages(hdc, images, copies.max(1)) };
        unsafe {
            DeleteDC(hdc);
        }
        result
    }

    /// 取打印机完整 DEVMODE，写入单双面设置后返回缓冲区（失败返回 None）。
    fn build_devmode(printer: &str, duplex: Duplex) -> Option<Vec<u8>> {
        if duplex == Duplex::Simplex {
            return None;
        }
        let device = wide(printer);
        unsafe {
            let mut handle = PRINTER_HANDLE::default();
            if OpenPrinterW(device.as_ptr(), &mut handle, std::ptr::null()) == 0 {
                return None;
            }
            // 先问驱动要多大缓冲
            let size = DocumentPropertiesW(
                std::ptr::null_mut(),
                handle,
                device.as_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            );
            if size <= 0 {
                ClosePrinter(handle);
                return None;
            }
            let mut buf = vec![0u8; size as usize];
            let dm = buf.as_mut_ptr() as *mut DEVMODEW;
            let got = DocumentPropertiesW(
                std::ptr::null_mut(),
                handle,
                device.as_ptr(),
                dm,
                std::ptr::null_mut(),
                DM_OUT_BUFFER,
            );
            if got < 0 {
                ClosePrinter(handle);
                return None;
            }
            (*dm).dmFields |= DM_DUPLEX;
            (*dm).dmDuplex = duplex.dm_value();
            // 把改动合并回驱动认可的有效 DEVMODE
            let merged = DocumentPropertiesW(
                std::ptr::null_mut(),
                handle,
                device.as_ptr(),
                dm,
                dm,
                DM_IN_BUFFER | DM_OUT_BUFFER,
            );
            ClosePrinter(handle);
            if merged < 0 {
                return None;
            }
            Some(buf)
        }
    }

    struct PageBuf {
        bits: Vec<u8>,
        bmi: BITMAPINFO,
        w: i32,
        h: i32,
        target_w: i32,
        target_h: i32,
    }

    /// 多页打印：同一打印任务内逐页提交（可指定份数）。
    unsafe fn draw_pages(hdc: HDC, images: &[RgbaImage], copies: u32) -> Result<(), String> {
        if images.is_empty() {
            return Err("没有可打印的内容".to_owned());
        }
        let dpi_x = GetDeviceCaps(hdc, LOGPIXELSX as i32).max(72) as f32;
        let dpi_y = GetDeviceCaps(hdc, LOGPIXELSY as i32).max(72) as f32;

        let mut pages = Vec::with_capacity(images.len());
        for img in images {
            // 图片按 300DPI 解释物理尺寸
            let mm_w = img.width() as f32 / 300.0 * 25.4;
            let mm_h = img.height() as f32 / 300.0 * 25.4;
            let target_w = (mm_w / 25.4 * dpi_x).round().max(1.0) as i32;
            let target_h = (mm_h / 25.4 * dpi_y).round().max(1.0) as i32;

            // RGBA → BGRA（StretchDIBits 的 32bpp BI_RGB 期望 BGRA）
            let mut bits = img.as_raw().clone();
            for px in bits.as_chunks_mut::<4>().0 {
                px.swap(0, 2);
            }

            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize =
                std::mem::size_of::<windows_sys::Win32::Graphics::Gdi::BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = img.width() as i32;
            bmi.bmiHeader.biHeight = -(img.height() as i32); // 自上而下
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            pages.push(PageBuf {
                bits,
                bmi,
                w: img.width() as i32,
                h: img.height() as i32,
                target_w,
                target_h,
            });
        }

        let doc_name = wide("浩玥工具箱");
        let mut doc: DOCINFOW = std::mem::zeroed();
        doc.cbSize = std::mem::size_of::<DOCINFOW>() as i32;
        doc.lpszDocName = doc_name.as_ptr();

        if StartDocW(hdc, &doc) <= 0 {
            return Err("打印机拒绝了打印任务".to_owned());
        }
        for _ in 0..copies.max(1) {
            for page in &pages {
                if StartPage(hdc) <= 0 {
                    let _ = EndDoc(hdc);
                    return Err("开始打印页失败".to_owned());
                }
                StretchDIBits(
                    hdc,
                    0,
                    0,
                    page.target_w,
                    page.target_h,
                    0,
                    0,
                    page.w,
                    page.h,
                    page.bits.as_ptr() as *const _,
                    &page.bmi,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
                if EndPage(hdc) <= 0 {
                    let _ = EndDoc(hdc);
                    return Err("提交打印页失败".to_owned());
                }
            }
        }
        if EndDoc(hdc) <= 0 {
            return Err("结束打印任务失败".to_owned());
        }
        Ok(())
    }

    /// 默认打印机名（无则返回空串）。
    pub fn default_printer() -> String {
        unsafe {
            let mut len: u32 = 0;
            GetDefaultPrinterW(std::ptr::null_mut(), &mut len);
            if len > 0 {
                let mut buf = vec![0u16; len as usize];
                if GetDefaultPrinterW(buf.as_mut_ptr(), &mut len) != 0 {
                    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                    return String::from_utf16_lossy(&buf[..end]);
                }
            }
        }
        printers().into_iter().next().unwrap_or_default()
    }
}

#[cfg(windows)]
pub use imp::{default_printer, print_image, print_image_ex, print_images, printers, Duplex};

#[cfg(not(windows))]
mod imp {
    use image::RgbaImage;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Duplex {
        #[default]
        Simplex,
        LongEdge,
        ShortEdge,
    }

    impl Duplex {
        pub fn labels() -> &'static [&'static str] {
            &["单面", "双面（长边翻转）", "双面（短边翻转）"]
        }
        pub fn from_index(i: usize) -> Duplex {
            match i {
                1 => Duplex::LongEdge,
                2 => Duplex::ShortEdge,
                _ => Duplex::Simplex,
            }
        }
    }

    pub fn printers() -> Vec<String> {
        Vec::new()
    }

    pub fn print_image(_img: &RgbaImage, _printer: &str, _copies: u32) -> Result<(), String> {
        Err("当前平台不支持直接打印".to_owned())
    }

    pub fn print_image_ex(
        _img: &RgbaImage,
        _printer: &str,
        _copies: u32,
        _duplex: Duplex,
    ) -> Result<(), String> {
        Err("当前平台不支持直接打印".to_owned())
    }

    pub fn print_images(
        _images: &[RgbaImage],
        _printer: &str,
        _copies: u32,
        _duplex: Duplex,
    ) -> Result<(), String> {
        Err("当前平台不支持直接打印".to_owned())
    }

    pub fn default_printer() -> String {
        String::new()
    }
}

#[cfg(not(windows))]
pub use imp::{default_printer, print_image, print_image_ex, print_images, printers, Duplex};

#[cfg(test)]
mod tests {
    use super::*;

    /// 枚举打印机不得崩溃（无打印机时返回空列表）。
    #[test]
    fn 枚举打印机安全() {
        let list = printers();
        assert!(list.len() < 64);
    }

    /// 无打印机时打印应返回可读错误而不是 panic。
    #[test]
    fn 无打印机时报错而非崩溃() {
        let img = image::RgbaImage::from_pixel(10, 10, image::Rgba([255, 255, 255, 255]));
        let result = print_image(&img, "", 1);
        assert!(result.is_err());
    }
}
