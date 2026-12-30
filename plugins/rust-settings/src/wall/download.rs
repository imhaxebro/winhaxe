//! Offline build: remote wallpaper downloading is disabled (WinINet removed).
use crate::*;
use std::time::{Duration, Instant};

pub(super) const MAX_TIME: Duration = Duration::from_secs(5 * 60);

pub(super) fn not_opened() -> String {
    t!("Загрузка отключена в офлайн-сборке", "Downloads are disabled in this offline build", tr: "Bu çevrimdışı sürümde indirme devre dışı").into()
}

pub(super) fn fetch(_url: &str, _until: Instant) -> Result<(String, Vec<u8>), String> {
    Err(not_opened())
}
