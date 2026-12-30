//! Offline build: anonymous dev release downloads are disabled.
use super::DevError;
use super::winhttp::parse_https_url;
use std::io::Write;

const DEV_HOST: &str = "github.com";
const DEV_PREFIX: &str = "/HuhDept/WinRust/releases/download/dev/";

pub fn is_allowed_dev_release_url(url: &str) -> bool {
    let Ok(p) = parse_https_url(url) else { return false };
    p.host == DEV_HOST
        && p.port == 443
        && p.path_and_query.starts_with(DEV_PREFIX)
        && !p.path_and_query.contains("..")
        && !p.path_and_query.contains('\\')
}

pub fn download_public_dev_asset(_url: &str, _max_bytes: u64, _dst: &mut dyn Write) -> Result<u64, DevError> {
    Err(DevError::Network("Offline build: updates disabled".into()))
}

pub fn get_public_dev_bytes(_url: &str, _max_bytes: u64) -> Result<Vec<u8>, DevError> {
    Err(DevError::Network("Offline build: updates disabled".into()))
}
