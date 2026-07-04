use std::sync::{Arc, Mutex};

use eframe::egui;
use egui::{
    Align2, Color32, ColorImage, FontId, Pos2, Rect, Sense, Slider, Stroke,
    TextureHandle, Vec2, ViewportBuilder,
};

use crate::config::{Config, OverlayConfig, TimerConfig, ZoneConfig};

struct SetupApp {
    screen_image: ColorImage,
    screen_w: f32,
    screen_h: f32,
    texture: Option<TextureHandle>,

    zone_x: f32,
    zone_y: f32,
    zone_w: f32,
    zone_h: f32,

    overlay_x: f32,
    overlay_y: f32,
    overlay_w: f32,
    overlay_h: f32,

    drag_mode: DragMode,

    red_min: u8,
    green_max: u8,
    blue_max: u8,
    match_pct: f64,

    result: Arc<Mutex<Option<Config>>>,
}

#[derive(PartialEq)]
enum DragMode {
    Zone,
    Overlay,
}

impl SetupApp {
    fn calc_overlay_xy(&self) -> (f32, f32) {
        if self.overlay_x == 0.0 && self.overlay_y == 0.0 {
            let x = self.zone_x + self.zone_w.abs() * 0.5 - self.overlay_w * 0.5;
            let y = self.zone_y + self.zone_h.abs();
            (x.max(0.0), y.max(0.0))
        } else {
            (self.overlay_x, self.overlay_y)
        }
    }
}

impl eframe::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let texture_id = {
            let t = self
                .texture
                .get_or_insert_with(|| ctx.load_texture("screenshot", self.screen_image.clone(), Default::default()));
            t.id()
        };

        let (auto_ox, auto_oy) = self.calc_overlay_xy();
        let scr_w = self.screen_w;
        let scr_h = self.screen_h;
        let ovw = self.overlay_w;
        let ovh = self.overlay_h;

        let dm_zone = self.drag_mode == DragMode::Zone;
        let dm_overlay = self.drag_mode == DragMode::Overlay;
        let oxz = self.overlay_x;
        let oyz = self.overlay_y;

        egui::SidePanel::right("controls")
            .resizable(false)
            .default_width(250.0)
            .show(ctx, |ui| {
                let dm = &mut self.drag_mode;

                ui.heading("Bomb Timer Setup");
                ui.separator();

                ui.label("Mode:");
                ui.horizontal(|ui| {
                    if ui.selectable_label(*dm == DragMode::Zone, "Zone").clicked() {
                        *dm = DragMode::Zone;
                    }
                    if ui.selectable_label(*dm == DragMode::Overlay, "Overlay").clicked() {
                        if self.overlay_x == 0.0 && self.overlay_y == 0.0 {
                            self.overlay_x = auto_ox;
                            self.overlay_y = auto_oy;
                        }
                        *dm = DragMode::Overlay;
                    }
                });
                ui.separator();

                ui.label("Scan Zone:");
                ui.label(format!(
                    "  X:{} Y:{} W:{} H:{}",
                    self.zone_x as i32, self.zone_y as i32,
                    self.zone_w.abs() as i32, self.zone_h.abs() as i32,
                ));

                ui.label("Overlay Pos:");
                ui.label(format!("  X:{} Y:{}", auto_ox as i32, auto_oy as i32));

                ui.separator();
                ui.add(Slider::new(&mut self.red_min, 0..=255).text("Red min"));
                ui.add(Slider::new(&mut self.green_max, 0..=255).text("Green max"));
                ui.add(Slider::new(&mut self.blue_max, 0..=255).text("Blue max"));

                let mut mp = self.match_pct as f32;
                ui.add(Slider::new(&mut mp, 1.0..=50.0).text("Match %"));
                self.match_pct = mp as f64;

                ui.separator();
                ui.label("Overlay fine-tune:");
                let mut ox = auto_ox;
                let mut oy = auto_oy;
                if ui.add(Slider::new(&mut ox, 0.0..=scr_w - 100.0).text("X")).changed() {
                    self.overlay_x = ox;
                }
                if ui.add(Slider::new(&mut oy, 0.0..=scr_h - 60.0).text("Y")).changed() {
                    self.overlay_y = oy;
                }

                ui.separator();
                ui.add_space(8.0);

                if ui.button("Save && Start").clicked() {
                    let (ox, oy) = self.calc_overlay_xy();
                    let cfg = Config {
                        zone: ZoneConfig {
                            x: self.zone_x as i32,
                            y: self.zone_y as i32,
                            width: (self.zone_w.abs() as i32).max(10),
                            height: (self.zone_h.abs() as i32).max(10),
                            red_min: self.red_min,
                            green_max: self.green_max,
                            blue_max: self.blue_max,
                            match_percent: self.match_pct,
                        },
                        overlay: OverlayConfig {
                            x: ox as i32,
                            y: oy as i32,
                            width: 100,
                            height: 60,
                            font_size: 52,
                        },
                        timer: TimerConfig {
                            start_seconds: 40,
                            cooldown_ms: 1500,
                            warning_at: 10,
                        },
                    };
                    *self.result.lock().unwrap() = Some(cfg);
                    ctx.send_viewport_cmd(egui::viewport::ViewportCommand::Close);
                }

                if ui.button("Cancel").clicked() {
                    ctx.send_viewport_cmd(egui::viewport::ViewportCommand::Close);
                }

                ui.separator();
                ui.add_space(20.0);
                ui.label("Drag on screenshot to position");
                ui.label("Zone or Overlay (select mode ^)");
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            let available = ui.available_size();
            let aspect = scr_w / scr_h;
            let mut img_w = available.x;
            let mut img_h = img_w / aspect;
            if img_h > available.y {
                img_h = available.y;
                img_w = img_h * aspect;
            }
            let img_size = Vec2::new(img_w, img_h);
            let (rect, response) = ui.allocate_exact_size(img_size, Sense::click_and_drag());

            ui.painter().image(
                texture_id,
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );

            let zx0 = self.zone_x;
            let zy0 = self.zone_y;
            let zw0 = self.zone_w;
            let zh0 = self.zone_h;

            if dm_zone {
                if response.drag_started() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let rel_x = (pos.x - rect.min.x) / rect.width() * scr_w;
                        let rel_y = (pos.y - rect.min.y) / rect.height() * scr_h;
                        self.zone_x = rel_x.max(0.0);
                        self.zone_y = rel_y.max(0.0);
                        self.zone_w = 0.0;
                        self.zone_h = 0.0;
                    }
                }
                if response.dragged() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let rel_x = (pos.x - rect.min.x) / rect.width() * scr_w;
                        let rel_y = (pos.y - rect.min.y) / rect.height() * scr_h;
                        self.zone_w = rel_x - self.zone_x;
                        self.zone_h = rel_y - self.zone_y;
                    }
                }
            }

            if dm_overlay {
                if response.drag_started() {
                    if self.overlay_x == 0.0 && self.overlay_y == 0.0 {
                        self.overlay_x = auto_ox;
                        self.overlay_y = auto_oy;
                    }
                }
                if response.dragged() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let rel_x = (pos.x - rect.min.x) / rect.width() * scr_w;
                        let rel_y = (pos.y - rect.min.y) / rect.height() * scr_h;
                        self.overlay_x =
                            (rel_x - ovw * 0.5).clamp(0.0, scr_w - ovw);
                        self.overlay_y =
                            (rel_y - ovh * 0.5).clamp(0.0, scr_h - ovh);
                    }
                }
            }

            let scale_x = rect.width() / scr_w;
            let scale_y = rect.height() / scr_h;

            let zx = rect.min.x + zx0 * scale_x;
            let zy = rect.min.y + zy0 * scale_y;
            let zw = zw0 * scale_x;
            let zh = zh0 * scale_y;

            let (ox, oy) = if oxz == 0.0 && oyz == 0.0 {
                (auto_ox, auto_oy)
            } else {
                (oxz, oyz)
            };

            let ovx = rect.min.x + ox * scale_x;
            let ovy = rect.min.y + oy * scale_y;
            let ovw_scr = ovw * scale_x;
            let ovh_scr = ovh * scale_y;

            // zone (red)
            ui.painter().rect_stroke(
                Rect::from_min_size(Pos2::new(zx, zy), Vec2::new(zw, zh)),
                0.0,
                Stroke::new(2.0, Color32::RED),
            );
            if zw > 0.0 && zh > 0.0 {
                let label = format!("{}x{}", zw0.abs() as i32, zh0.abs() as i32);
                ui.painter().text(
                    Pos2::new(zx + 4.0, zy - 2.0),
                    Align2::LEFT_BOTTOM,
                    label,
                    FontId::proportional(14.0),
                    Color32::RED,
                );
            }

            // overlay (blue)
            ui.painter().rect_stroke(
                Rect::from_min_size(Pos2::new(ovx, ovy), Vec2::new(ovw_scr, ovh_scr)),
                2.0,
                Stroke::new(2.0, Color32::BLUE),
            );
            ui.painter().text(
                Pos2::new(ovx + 4.0, ovy + 2.0),
                Align2::LEFT_TOP,
                format!("Timer {}x{}", ovw as i32, ovh as i32),
                FontId::proportional(13.0),
                Color32::BLUE,
            );
        });
    }
}

pub fn run_setup() -> anyhow::Result<Option<Config>> {
    let (pixels, screen_w, screen_h) = capture_screenshot()?;

    let mut rgba = vec![0u8; (screen_w * screen_h * 4) as usize];
    for y in 0..screen_h {
        for x in 0..screen_w {
            let src = ((y * screen_w + x) * 4) as usize;
            let dst = ((y * screen_w + x) * 4) as usize;
            rgba[dst] = pixels[src + 2];
            rgba[dst + 1] = pixels[src + 1];
            rgba[dst + 2] = pixels[src];
            rgba[dst + 3] = 255;
        }
    }

    let color_image = ColorImage::from_rgba_unmultiplied(
        [screen_w as usize, screen_h as usize],
        &rgba,
    );

    let result = Arc::new(Mutex::new(None));

    let sw = screen_w as f32;
    let sh = screen_h as f32;

    let app = SetupApp {
        screen_image: color_image,
        screen_w: sw,
        screen_h: sh,
        texture: None,
        zone_x: sw * 0.35,
        zone_y: sh * 0.25,
        zone_w: 105.0,
        zone_h: 43.0,
        overlay_x: 0.0,
        overlay_y: 0.0,
        overlay_w: 100.0,
        overlay_h: 60.0,
        drag_mode: DragMode::Zone,
        red_min: 175,
        green_max: 65,
        blue_max: 65,
        match_pct: 4.0,
        result: result.clone(),
    };

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_inner_size(Vec2::new(1100.0, 700.0)),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "Bomb Timer - Setup",
        options,
        Box::new(|_cc| Ok(Box::new(app))),
    );

    let cfg = result.lock().unwrap().take();
    Ok(cfg)
}

fn capture_screenshot() -> anyhow::Result<(Vec<u8>, i32, i32)> {
    unsafe {
        use windows::Win32::Graphics::Gdi::*;

        let hdc = GetDC(None);
        let screen_w = GetDeviceCaps(hdc, HORZRES);
        let screen_h = GetDeviceCaps(hdc, VERTRES);

        let mem_dc = CreateCompatibleDC(hdc);

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: screen_w,
                biHeight: -screen_h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bitmap = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
        SelectObject(mem_dc, bitmap);
        let _ = BitBlt(mem_dc, 0, 0, screen_w, screen_h, hdc, 0, 0, SRCCOPY);
        let _ = ReleaseDC(None, hdc);

        let pixel_count = (screen_w * screen_h * 4) as usize;
        let mut pixels = vec![0u8; pixel_count];
        std::ptr::copy_nonoverlapping(bits as *const u8, pixels.as_mut_ptr(), pixel_count);

        let _ = DeleteDC(mem_dc);
        let _ = DeleteObject(bitmap);

        Ok((pixels, screen_w, screen_h))
    }
}
