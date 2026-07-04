mod config;
mod detector;
mod overlay;
mod setup;

use anyhow::Result;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const CONFIG_PATH: &str = "config.json";

fn main() -> Result<()> {
    let config_path = Path::new(CONFIG_PATH);
    let args: Vec<String> = std::env::args().collect();
    let force_setup = args.len() > 1 && args[1] == "--setup";

    let config = if force_setup || !config::Config::exists(config_path) {
        match setup::run_setup()? {
            Some(cfg) => {
                cfg.save_with_comments(config_path)?;
                println!("Config saved to {}", CONFIG_PATH);
                cfg
            }
            None => {
                println!("Setup cancelled.");
                return Ok(());
            }
        }
    } else {
        config::Config::load(config_path)?
    };

    run_tracker(&config, config_path)?;

    Ok(())
}

fn run_tracker(config: &config::Config, config_path: &Path) -> Result<()> {
    let mut detector = detector::Detector::new(
        config.zone.width,
        config.zone.height,
        config.zone.red_min,
        config.zone.green_max,
        config.zone.blue_max,
        config.zone.match_percent,
    )?;

    let overlay_x = if config.overlay.x != 0 {
        config.overlay.x
    } else {
        config.zone.x + config.zone.width / 2 - config.overlay.width / 2
    };

    let overlay_y = if config.overlay.y != 0 {
        config.overlay.y
    } else {
        config.zone.y + config.zone.height
    };

    let overlay = overlay::Overlay::new(
        overlay_x,
        overlay_y,
        config.overlay.width,
        config.overlay.height,
        config_path.to_str().map(|s| s.to_string()),
    )?;

    println!("Tracking bomb timer at zone ({}, {} : {}x{})",
        config.zone.x, config.zone.y, config.zone.width, config.zone.height);
    println!("Overlay at ({}, {})", overlay_x, overlay_y);
    println!("Press Ctrl+C to stop.");

    let running = Arc::new(AtomicBool::new(true));
    let r = running.clone();

    ctrlc::set_handler(move || {
        r.store(false, Ordering::SeqCst);
    })
    .ok();

    while running.load(Ordering::SeqCst) {
        if !overlay.process_messages() {
            break;
        }

        match detector.capture(config.zone.x, config.zone.y) {
            Ok(red_detected) => {
                overlay.set_red_detected(red_detected);
            }
            Err(e) => {
                eprintln!("Capture error: {}", e);
            }
        }

        std::thread::sleep(Duration::from_millis(10));
    }

    println!("Shutting down...");
    Ok(())
}
