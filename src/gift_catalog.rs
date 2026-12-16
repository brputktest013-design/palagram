//! Встроенный каталог Telegram-подарков и их улучшенных моделей.
//!
//! Нужен офлайн: в Firebase лежат только выложенные админом подарки, а список
//! вариантов для кнопки «Улучшить» должен быть доступен сразу.

use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct CatalogGift {
    pub id: String,
    pub n: String,
    pub e: String,
    #[serde(default)]
    pub c: String,
    pub u: Vec<String>,
    pub img: String,
}

static CATALOG: OnceLock<Vec<CatalogGift>> = OnceLock::new();

pub fn all() -> &'static [CatalogGift] {
    CATALOG
        .get_or_init(|| {
            serde_json::from_str(include_str!("gift_catalog.json")).unwrap_or_default()
        })
        .as_slice()
}

pub fn by_tg(tg: &str) -> Option<&'static CatalogGift> {
    let tg = tg.trim();
    if tg.is_empty() {
        return None;
    }
    all().iter().find(|gift| gift.id.eq_ignore_ascii_case(tg))
}

pub fn variants_for(tg: &str) -> Vec<String> {
    by_tg(tg).map(|gift| gift.u.clone()).unwrap_or_default()
}

pub fn image_for(tg: &str) -> String {
    by_tg(tg)
        .map(|gift| gift.img.clone())
        .filter(|img| !img.is_empty())
        .unwrap_or_else(|| format!("gifts/{tg}.webp"))
}
