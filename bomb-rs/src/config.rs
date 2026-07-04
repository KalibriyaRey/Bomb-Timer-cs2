use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Область сканирования экрана для поиска красного таймера
    pub zone: ZoneConfig,
    /// Прозрачное окно с отображаемым таймером поверх игры
    pub overlay: OverlayConfig,
    /// Настройки логики таймера
    pub timer: TimerConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZoneConfig {
    /// X-координата верхнего левого угла зоны сканирования (пиксели экрана)
    pub x: i32,
    /// Y-координата верхнего левого угла зоны сканирования (пиксели экрана)
    pub y: i32,
    /// Ширина зоны сканирования (пиксели)
    pub width: i32,
    /// Высота зоны сканирования (пиксели)
    pub height: i32,
    /// Минимальное значение красного канала (0-255). Пиксель считается "красным", если R > red_min
    pub red_min: u8,
    /// Максимальное значение зелёного канала (0-255). Пиксель считается "красным", если G < green_max
    pub green_max: u8,
    /// Максимальное значение синего канала (0-255). Пиксель считается "красным", если B < blue_max
    pub blue_max: u8,
    /// Какой процент пикселей в зоне должен совпадать, чтобы считать таймер активным (1.0 - 100.0)
    pub match_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlayConfig {
    /// X-координата окна оверлея на экране. 0 = авто-центр относительно зоны
    pub x: i32,
    /// Y-координата окна оверлея на экране. 0 = сразу под зоной
    pub y: i32,
    /// Ширина окна оверлея (пиксели)
    pub width: i32,
    /// Высота окна оверлея (пиксели)
    pub height: i32,
    /// Размер шрифта цифры таймера
    pub font_size: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimerConfig {
    /// Сколько секунд длится таймер (для CS:GO/CS2 — 40)
    pub start_seconds: i32,
    /// Через сколько мс после пропадания красного цвета сбрасывать таймер
    pub cooldown_ms: u64,
    /// При скольких секундах таймер становится красным (предупреждение)
    pub warning_at: i32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            zone: ZoneConfig {
                x: 910,
                y: 0,
                width: 105,
                height: 43,
                red_min: 175,
                green_max: 65,
                blue_max: 65,
                match_percent: 4.0,
            },
            overlay: OverlayConfig {
                x: 0,
                y: 0,
                width: 100,
                height: 60,
                font_size: 52,
            },
            timer: TimerConfig {
                start_seconds: 40,
                cooldown_ms: 1500,
                warning_at: 10,
            },
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Err(anyhow::anyhow!("Config file not found: {}", path.display()));
        }
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read config: {}", path.display()))?;
        let config: Config = serde_json::from_str(&content)
            .with_context(|| format!("Failed to parse config: {}", path.display()))?;
        Ok(config)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let content = serde_json::to_string_pretty(self)
            .context("Failed to serialize config")?;
        std::fs::write(path, &content)
            .with_context(|| format!("Failed to write config: {}", path.display()))?;
        Ok(())
    }

    pub fn save_with_comments(&self, path: &Path) -> Result<()> {
        let json = serde_json::to_value(self).context("Failed to serialize config")?;
        let commented = add_json_comments(&json, 0);
        let content = serde_json::to_string_pretty(&commented)
            .context("Failed to serialize commented config")?;
        std::fs::write(path, &content)
            .with_context(|| format!("Failed to write config: {}", path.display()))?;
        Ok(())
    }

    pub fn exists(path: &Path) -> bool {
        path.exists()
    }
}

fn add_json_comments(val: &serde_json::Value, depth: usize) -> serde_json::Value {
    match val {
        serde_json::Value::Object(map) => {
            let mut out = serde_json::Map::new();
            if depth == 0 {
                out.insert(
                    "_description".to_string(),
                    serde_json::Value::String(
                        "Bomb Timer Config — настройки отслеживания таймера бомбы.\n\
                         Координаты (x, y) — в пикселях экрана. Настроить можно:\n\
                         1) bomb-rs --setup  — графический режим\n\
                         2) Вручную в этом файле".to_string(),
                    ),
                );
            }
            for (k, v) in map {
                let comment = match (depth, k.as_str()) {
                    (0, "zone") => "Область сканирования: где искать красные пиксели таймера",
                    (0, "overlay") => "Окно оверлея: позиция, размер, шрифт",
                    (0, "timer") => "Логика таймера: длительность, сброс, предупреждение",
                    (1, "x") => "X-координата верхнего левого угла (пиксели)",
                    (1, "y") => "Y-координата верхнего левого угла (пиксели)",
                    (1, "width") => "Ширина области (пиксели)",
                    (1, "height") => "Высота области (пиксели)",
                    (1, "red_min") => "R канал: пиксель считается красным если R > red_min",
                    (1, "green_max") => "G канал: пиксель считается красным если G < green_max",
                    (1, "blue_max") => "B канал: пиксель считается красным если B < blue_max",
                    (1, "match_percent") => "Процент пикселей для срабатывания (1-100)",
                    (1, "font_size") => "Размер шрифта таймера",
                    (1, "start_seconds") => "Длительность таймера в секундах",
                    (1, "cooldown_ms") => "Сброс таймера через N мс после пропадания цвета",
                    (1, "warning_at") => "При скольких секундах менять цвет на красный",
                    (2, "x") => "X-координата оверлея (0 = авто)",
                    (2, "y") => "Y-координата оверлея (0 = авто)",
                    _ => "",
                };
                if !comment.is_empty() {
                    out.insert(
                        format!("_{k}_desc"),
                        serde_json::Value::String(comment.to_string()),
                    );
                }
                out.insert(k.clone(), add_json_comments(v, depth + 1));
            }
            serde_json::Value::Object(out)
        }
        _ => val.clone(),
    }
}
