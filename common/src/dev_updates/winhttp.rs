//! Offline build: WinHTTP transport is completely removed.
use super::{DevError, HttpClient, HttpResponse, MAX_REDIRECTS, Token, map_http_status};
use std::io::Write;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedUrl {
    pub host: String,
    pub port: u16,
    pub path_and_query: String,
}

/// Strictly parses an `https://` URL without userinfo or control characters.
pub fn parse_https_url(url: &str) -> Result<ParsedUrl, DevError> {
    if url.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return Err(DevError::InvalidRedirect("control characters in URL".into()));
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return Err(DevError::InvalidRedirect("only https:// URLs are allowed".into()));
    };
    let (authority, path_and_query) = match rest.find(['/', '?']) {
        Some(i) => (&rest[..i], if rest[i..].starts_with('?') { format!("/{}", &rest[i..]) } else { rest[i..].to_string() }),
        None => (rest, "/".to_string()),
    };
    if authority.is_empty() || authority.contains('@') {
        return Err(DevError::InvalidRedirect("invalid URL authority".into()));
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().map_err(|_| DevError::InvalidRedirect("invalid port".into()))?),
        None => (authority, 443),
    };
    if host.is_empty() || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') {
        return Err(DevError::InvalidRedirect("invalid host".into()));
    }
    Ok(ParsedUrl { host: host.to_ascii_lowercase(), port, path_and_query })
}

pub fn is_allowed_redirect_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    let ends_sub = |suffix: &str| h.strip_suffix(suffix).is_some_and(|pre| !pre.is_empty() && !pre.ends_with('.') && pre.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-'));
    ends_sub(".blob.core.windows.net")
        || h == "objects.githubusercontent.com"
        || h == "release-assets.githubusercontent.com"
        || ends_sub(".githubusercontent.com")
}

pub fn should_send_auth(hop: usize, target_host: &str) -> bool {
    hop == 0 && target_host.eq_ignore_ascii_case("api.github.com")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DownloadStep {
    Redirect(ParsedUrl),
    Done,
    Error(DevError),
}

pub(super) fn is_redirect_status(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

pub(super) fn classify_download_response(hop: usize, status: u16, headers: &[(String, String)], body_hint: &str) -> DownloadStep {
    if is_redirect_status(status) {
        if hop >= MAX_REDIRECTS {
            return DownloadStep::Error(DevError::InvalidRedirect("too many redirects".into()));
        }
        let Some(loc) = headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("Location")).map(|(_, v)| v.as_str()) else {
            return DownloadStep::Error(DevError::InvalidRedirect("missing Location header".into()));
        };
        let next = match parse_https_url(loc) {
            Ok(u) => u,
            Err(e) => return DownloadStep::Error(e),
        };
        if !is_allowed_redirect_host(&next.host) {
            return DownloadStep::Error(DevError::InvalidRedirect(format!("disallowed redirect host: {}", next.host)));
        }
        return DownloadStep::Redirect(next);
    }
    if (200..300).contains(&status) {
        DownloadStep::Done
    } else {
        DownloadStep::Error(map_http_status(status, headers, body_hint))
    }
}

pub struct WinHttpClient;

impl HttpClient for WinHttpClient {
    fn get_json(&self, _url: &str) -> Result<HttpResponse, DevError> {
        Err(DevError::Network("Offline build: updates disabled".into()))
    }

    fn download_artifact(&self, _url: &str, _token: &Token, _max_bytes: u64, _dst: &mut dyn Write) -> Result<u64, DevError> {
        Err(DevError::Network("Offline build: updates disabled".into()))
    }
}
