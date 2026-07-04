use anyhow::Result;
use windows::Win32::Graphics::Gdi::*;

pub struct Detector {
    mem_dc: HDC,
    bitmap: HBITMAP,
    bits: *mut u8,
    width: i32,
    height: i32,
    red_min: u8,
    green_max: u8,
    blue_max: u8,
    match_threshold: i32,
}

impl Detector {
    pub fn new(
        width: i32,
        height: i32,
        red_min: u8,
        green_max: u8,
        blue_max: u8,
        match_percent: f64,
    ) -> Result<Self> {
        unsafe {
            let hdc = GetDC(None);
            let mem_dc = CreateCompatibleDC(hdc);

            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };

            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;

            SelectObject(mem_dc, bitmap);
            let _ = ReleaseDC(None, hdc);
            let total_pixels = width * height;
            let threshold = (total_pixels as f64 * match_percent / 100.0).ceil() as i32;

            Ok(Self {
                mem_dc,
                bitmap,
                bits: bits as *mut u8,
                width,
                height,
                red_min,
                green_max,
                blue_max,
                match_threshold: threshold.max(1),
            })
        }
    }

    pub fn capture(&mut self, x: i32, y: i32) -> Result<bool> {
        unsafe {
            let hdc = GetDC(None);
            let _ = BitBlt(self.mem_dc, 0, 0, self.width, self.height, hdc, x, y, SRCCOPY)?;
            let _ = ReleaseDC(None, hdc);

            let total = (self.width * self.height) as usize;
            let pixels = std::slice::from_raw_parts(self.bits, total * 4);
            let mut matches = 0;
            for i in 0..total {
                let b = pixels[i * 4];
                let g = pixels[i * 4 + 1];
                let r = pixels[i * 4 + 2];
                if r > self.red_min && g < self.green_max && b < self.blue_max {
                    matches += 1;
                }
            }
            Ok(matches >= self.match_threshold)
        }
    }

}

impl Drop for Detector {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.mem_dc);
            let _ = DeleteObject(self.bitmap);
        }
    }
}
