use std::mem::size_of;
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

/// Renders a crisp 32x32 32-bit BGRA tray icon: a minimal printer silhouette with a reverse arrow accent.
pub fn create_tray_icon() -> Option<HICON> {
    const W: i32 = 32;
    const H: i32 = 32;
    let mut pixels = vec![0u32; (W * H) as usize];

    let mut set_px = |x: i32, y: i32, argb: u32| {
        if x >= 0 && x < W && y >= 0 && y < H {
            pixels[(y * W + x) as usize] = argb;
        }
    };

    let fill_rect = |pixels: &mut Vec<u32>, x0: i32, y0: i32, x1: i32, y1: i32, argb: u32| {
        for y in y0..=y1 {
            for x in x0..=x1 {
                if x >= 0 && x < W && y >= 0 && y < H {
                    pixels[(y * W + x) as usize] = argb;
                }
            }
        }
    };

    // Colors in ARGB (0xAARRGGBB)
    let bg_slate: u32 = 0xFF1E293B;
    let border: u32 = 0xFF334155;
    let paper: u32 = 0xFFF8FAFC;
    let paper_shadow: u32 = 0xFFCBD5E1;
    let accent_blue: u32 = 0xFF38BDF8;
    let accent_dark: u32 = 0xFF0284C7;

    // Rounded background badge
    for y in 1..31 {
        for x in 1..31 {
            let corner = (x <= 3 && y <= 3 && (x - 4) * (x - 4) + (y - 4) * (y - 4) > 7)
                || (x >= 28 && y <= 3 && (x - 27) * (x - 27) + (y - 4) * (y - 4) > 7)
                || (x <= 3 && y >= 28 && (x - 4) * (x - 4) + (y - 27) * (y - 27) > 7)
                || (x >= 28 && y >= 28 && (x - 27) * (x - 27) + (y - 27) * (y - 27) > 7);
            if !corner {
                let is_edge = x == 1 || x == 30 || y == 1 || y == 30;
                set_px(x, y, if is_edge { border } else { bg_slate });
            }
        }
    }

    // Printer top paper tray
    fill_rect(&mut pixels, 9, 4, 22, 10, paper);
    fill_rect(&mut pixels, 9, 4, 22, 4, paper_shadow);

    // Printer body
    fill_rect(&mut pixels, 5, 10, 26, 20, 0xFF475569);
    fill_rect(&mut pixels, 6, 11, 25, 19, 0xFF64748B);
    fill_rect(&mut pixels, 7, 13, 24, 15, 0xFF1E293B);

    // Output paper at bottom
    fill_rect(&mut pixels, 9, 18, 22, 27, paper);
    fill_rect(&mut pixels, 9, 18, 22, 18, paper_shadow);

    // Upward reverse arrow on the output sheet (blue)
    // Shaft
    fill_rect(&mut pixels, 15, 20, 16, 25, accent_dark);
    // Arrowhead pointing up
    fill_rect(&mut pixels, 15, 19, 16, 19, accent_blue);
    fill_rect(&mut pixels, 14, 20, 17, 20, accent_blue);
    fill_rect(&mut pixels, 13, 21, 18, 21, accent_blue);

    // Small status LED on printer
    fill_rect(&mut pixels, 22, 12, 23, 12, accent_blue);

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: W,
            biHeight: -H, // top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    unsafe {
        let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let color_bmp = match CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0)
        {
            Ok(b) => b,
            Err(_) => return None,
        };
        if !bits_ptr.is_null() {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits_ptr as *mut u32, pixels.len());
        }
        let mask_bmp = CreateBitmap(W, H, 1, 1, None);

        let icon_info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let icon = CreateIconIndirect(&icon_info).ok();

        let _ = DeleteObject(color_bmp);
        let _ = DeleteObject(mask_bmp);
        icon
    }
}
