use anyhow::{Result, bail, ensure};
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub fn validate_job_id(value: &str) -> Result<()> {
    let id =
        Uuid::parse_str(value).map_err(|_| anyhow::anyhow!("Invalid saved download identifier"))?;
    ensure!(
        id.hyphenated().to_string() == value,
        "Invalid saved download identifier"
    );
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Queued,
    Downloading,
    Paused,
    Complete,
    Failed,
}
impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Downloading => "Downloading",
            Self::Paused => "Paused",
            Self::Complete => "Complete",
            Self::Failed => "Failed",
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segment {
    pub start: u64,
    pub end: u64,
}
impl Segment {
    /// Both endpoints are inclusive. Saved plans are validated by `Plan::byte_order` first.
    pub(crate) fn byte_len(&self) -> u64 {
        self.end - self.start + 1
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RangePrefix {
    pub len: u64,
    pub sha256: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub size: u64,
    pub etag: String,
    pub final_url: String,
    // The index owns segment-{index}.part for the lifetime of this plan.
    #[serde(with = "segment_layout")]
    pub segments: Vec<Segment>,
}

pub(crate) const MAX_SEGMENTS: usize = 256;

impl Plan {
    /// The caller chooses the connection policy. The final part receives any remainder.
    pub(crate) fn new(size: u64, etag: String, final_url: String, count: usize) -> Result<Self> {
        ensure!(
            (1..=MAX_SEGMENTS).contains(&count) && (count as u64..=i64::MAX as u64).contains(&size),
            "Invalid initial download ranges"
        );
        let span = size / count as u64;
        let segments = (0..count)
            .map(|i| Segment {
                start: span * i as u64,
                end: if i + 1 == count {
                    size - 1
                } else {
                    span * (i as u64 + 1) - 1
                },
            })
            .collect();
        Ok(Self {
            size,
            etag,
            final_url,
            segments,
        })
    }

    /// Validate the complete partition and return physical indices in byte order.
    pub(crate) fn byte_order(&self) -> Result<Vec<usize>> {
        ensure!(
            self.size > 0
                && self.size <= i64::MAX as u64
                && !self.segments.is_empty()
                && self.segments.len() <= MAX_SEGMENTS,
            "Invalid saved ranges. Restart this download."
        );
        let mut order: Vec<_> = (0..self.segments.len()).collect();
        order.sort_unstable_by_key(|&i| self.segments[i].start);
        let mut next = 0;
        for &index in &order {
            let segment = &self.segments[index];
            ensure!(
                segment.start == next && segment.start <= segment.end && segment.end < self.size,
                "Invalid saved ranges. Restart this download."
            );
            next = segment.end + 1;
        }
        ensure!(
            next == self.size,
            "Invalid saved ranges. Restart this download."
        );
        Ok(order)
    }
}

// Legacy builds assume an array is already in byte order and spawn all its parts.
// Give adaptive layouts a versioned representation those builds cannot misread.
mod segment_layout {
    use super::Segment;
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    #[derive(Serialize, Deserialize)]
    struct Versioned {
        version: u8,
        parts: Vec<Segment>,
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Legacy(Vec<Segment>),
        Versioned(Versioned),
    }

    pub fn serialize<S: Serializer>(parts: &[Segment], serializer: S) -> Result<S::Ok, S::Error> {
        if parts.len() <= 4 && parts.windows(2).all(|p| p[0].start < p[1].start) {
            parts.serialize(serializer)
        } else {
            #[derive(Serialize)]
            struct Layout<'a> {
                version: u8,
                parts: &'a [Segment],
            }
            Layout { version: 2, parts }.serialize(serializer)
        }
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<Segment>, D::Error> {
        match Stored::deserialize(deserializer)? {
            Stored::Legacy(parts) => Ok(parts),
            Stored::Versioned(Versioned { version: 2, parts }) => Ok(parts),
            Stored::Versioned(_) => Err(D::Error::custom("Unsupported saved range layout version")),
        }
    }
}
/// Some handoffs carry a reviewed page origin for local-network authorization
/// without granting permission to send that origin as a Referer.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct BrowserHandoff {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub request_id: String,
    pub url: String,
    pub name: String,
    /// Only new, unnamed jobs may accept a server name. Legacy records keep theirs.
    #[serde(default)]
    pub server_name_pending: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_page: Option<String>,
    /// Browser handoffs without a referrer still require destination checks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) browser_handoff: Option<BrowserHandoff>,
    /// The other two reviewed origins come from the recovery page and accepted URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) recovery_original_origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_fallback: Option<crate::link_fallback::State>,
    /// Reader-derived files must keep their network boundary across restarts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub public_only: bool,
    /// Some generated links permit only one transfer connection.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub single_connection: bool,
    /// The browser matched this public MP4 to the selected TikTok player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tiktok_player: Option<crate::browser_relay::Session>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab_file: Option<crate::browser_video::OfferedFile>,
    pub directory: PathBuf,
    pub status: Status,
    /// Queued files continue after reset. Paused, non-resumable files need review.
    #[serde(default)]
    pub quota_waiting: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk_wait: Option<crate::disk_space::Wait>,
    pub downloaded: u64,
    pub total: Option<u64>,
    /// Digest of a whole HTTP response, recorded only after EOF and a successful disk sync.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub received_sha256: Option<String>,
    /// SHA-256 for each fully received HTTP range, in assembly order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub received_range_sha256: Vec<String>,
    /// Network-verified prefixes, indexed by the physical segment file, even after a split.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub range_prefixes: Vec<Option<RangePrefix>>,
    pub plan: Option<Plan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<crate::provider::State>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hls: Option<crate::hls::Download>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ftp: Option<crate::ftp::State>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub torrent: Option<crate::torrent::State>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<crate::synchronization::RemoteFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synchronization: Option<crate::synchronization::State>,
    #[serde(default, skip_serializing_if = "crate::integrity::State::is_default")]
    pub integrity: crate::integrity::State,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_file: Option<crate::capture::ExpectedFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authentication: Option<crate::auth::Binding>,
    #[serde(default, skip_serializing_if = "crate::retry::State::is_default")]
    pub retry: crate::retry::State,
    pub error: Option<String>,
    pub saved_path: Option<PathBuf>,
    pub created: u64,
}
impl Job {
    /// Repeats a download under the same page and network limits. Credentials, saved progress
    /// and anything that belongs to one browser session stay behind.
    pub fn keep_network_rules(&mut self, original: &Self) {
        self.source_page.clone_from(&original.source_page);
        self.browser_handoff = original.browser_handoff.clone().or_else(|| {
            original
                .browser_scope()
                .is_some()
                .then(BrowserHandoff::default)
        });
        self.public_only = original.public_only;
        self.single_connection = original.single_connection;
    }

    /// Shared by assembly, recovery, disk-space checks and partial download cleanup.
    pub fn assembly_path(&self) -> PathBuf {
        self.directory
            .join(format!(".idm-ex-{}.assembling", self.id))
    }

    pub(crate) fn browser_scope(&self) -> Option<crate::network_scope::BrowserScope> {
        // Old page-link and desktop Grabber items shared the batch: prefix.
        // Without a recorded page neither can safely authorize local requests.
        (self.browser_handoff.is_some()
            || self.source_page.is_some()
            || self.request_id.starts_with("batch:")
            || self.request_id.starts_with("capture:")
            || self.request_id.starts_with("login:"))
        .then(|| {
            crate::network_scope::BrowserScope::new(
                self.browser_handoff
                    .as_ref()
                    .and_then(|source| source.origin.as_deref())
                    .or(self.source_page.as_deref()),
            )
        })
    }
    pub(crate) fn has_http_checkpoint(&self) -> bool {
        self.received_sha256.is_some() || !self.received_range_sha256.is_empty()
    }

    pub(crate) fn can_finalize_offline(&self) -> bool {
        // A provider may refresh its processing plan, and a synchronization
        // check may probe the origin even when a complete response is cached.
        (self.has_http_checkpoint()
            || self
                .hls
                .as_ref()
                .is_some_and(crate::hls::Download::all_parts_saved))
            && self.provider.is_none()
            && self.torrent.is_none()
            && self
                .synchronization
                .as_ref()
                .is_none_or(|state| state.phase != crate::synchronization::Phase::Checking)
    }

    /// These files are bound to the reviewed URL and a live browser session.
    /// A regular download sent from the extension does not have this constraint.
    pub fn requires_browser_tab(&self) -> bool {
        self.tab_file.is_some() || self.tiktok_player.is_some()
    }

    pub fn supports_resume(&self) -> bool {
        self.received_sha256.is_some()
            || self.plan.is_some()
            || self.hls.is_some()
            || self.ftp.is_some()
            || self.torrent.is_some()
            || self
                .provider
                .as_ref()
                .is_some_and(|provider| provider.media.is_some())
    }

    pub fn validate_persisted(&self) -> Result<()> {
        validate_job_id(&self.id)?;
        if let Some(file) = &self.tab_file {
            file.validate(self.source_page.as_deref().unwrap_or_default())?;
            ensure!(
                self.url == file.url
                    && self.single_connection
                    && !self.public_only
                    && self.tiktok_player.is_none()
                    && self.authentication.is_none()
                    && self.hls.is_none()
                    && self.torrent.is_none()
                    && self.ftp.is_none()
                    && self.provider.is_none()
                    && self.link_fallback.is_none()
                    && self.synchronization.is_none()
                    && self.expected_file.is_none(),
                "Invalid saved tab download"
            );
        }
        if let Some(session) = &self.tiktok_player {
            let media = crate::tiktok::media_url(&self.url)?;
            session.validate()?;
            ensure!(
                !self.public_only
                    && self.single_connection
                    && self.authentication.is_none()
                    && self.source_page.as_deref() == Some(&session.page)
                    && session.origins == [media.origin().ascii_serialization()]
                    && self
                        .expected_file
                        .as_ref()
                        .is_some_and(|file| file.mime == "video/mp4"
                            && (1..=crate::hls::MAX_PART_BYTES).contains(&file.size)),
                "Invalid saved TikTok player download"
            );
        }
        let valid_hash =
            |hash: &str| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
        if !self.range_prefixes.is_empty() {
            let plan = self
                .plan
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("Missing saved HTTP range plan"))?;
            plan.byte_order()?;
            ensure!(
                self.range_prefixes.len() <= plan.segments.len()
                    && self
                        .range_prefixes
                        .iter()
                        .zip(&plan.segments)
                        .all(|(prefix, range)| {
                            prefix.as_ref().is_none_or(|p| {
                                p.len > 0 && p.len <= range.byte_len() && valid_hash(&p.sha256)
                            })
                        })
                    && self.provider.is_none()
                    && self.torrent.is_none()
                    && self.ftp.is_none()
                    && self.hls.is_none()
                    && !crate::mega::is_url(&self.url),
                "Invalid saved HTTP range checkpoint. Restart this download."
            );
        }
        if self.has_http_checkpoint() {
            let valid_parts = match (&self.received_sha256, &self.plan) {
                (Some(hash), None) => self.received_range_sha256.is_empty() && valid_hash(hash),
                (None, Some(plan)) => {
                    plan.byte_order()?;
                    self.provider.is_none()
                        && self.downloaded == plan.size
                        && self.received_range_sha256.len() == plan.segments.len()
                        && self
                            .received_range_sha256
                            .iter()
                            .all(|hash| valid_hash(hash))
                }
                _ => false,
            };
            ensure!(
                valid_parts
                    && self.total == Some(self.downloaded)
                    && self.ftp.is_none()
                    && self.hls.is_none()
                    && self.torrent.is_none()
                    && !crate::mega::is_url(&self.url)
                    && self
                        .provider
                        .as_ref()
                        .is_none_or(|p| p.plan.is_some() && p.media.is_none()),
                "Invalid saved HTTP completion checkpoint. Restart this download."
            );
        }
        if let Some(torrent) = &self.torrent {
            torrent.validate(&self.url)?;
            ensure!(
                self.provider.is_none()
                    && self.hls.is_none()
                    && self.ftp.is_none()
                    && self.plan.is_none()
                    && self.remote.is_none()
                    && self.synchronization.is_none()
                    && self.expected_file.is_none()
                    && self.authentication.is_none()
                    && self.link_fallback.is_none(),
                "Invalid saved torrent download state"
            );
        } else {
            ensure!(
                !crate::torrent::is_magnet(&self.url),
                "Missing saved torrent download state"
            );
        }
        if let Some(provider) = &self.provider {
            provider.validate()?;
            ensure!(
                self.hls.is_none()
                    && self.ftp.is_none()
                    && self.authentication.is_none()
                    && self.synchronization.is_none()
                    && self.expected_file.is_none()
                    && self.link_fallback.is_none(),
                "Provider downloads cannot carry another download type or saved login"
            );
        }
        if let Some(state) = &self.link_fallback {
            state.validate(self)?;
        }
        if crate::mega::is_url(&self.url) {
            crate::mega::validate_job(self)?;
        }
        if crate::wetransfer::is_url(&self.url) {
            crate::wetransfer::validate_job(self)?;
        }
        if let Some(page) = &self.source_page {
            validate_url(page)?;
        }
        if let Some(ftp) = &self.ftp {
            ftp.validate(&self.url)?;
            ensure!(
                self.hls.is_none()
                    && self.plan.is_none()
                    && self.synchronization.is_none()
                    && self.remote.is_none()
                    && self.expected_file.is_none(),
                "Invalid saved FTP download state"
            );
            if let Some(binding) = &self.authentication {
                ensure!(
                    ftp.security != crate::ftp::Security::Plain
                        && binding.kind == crate::auth::Kind::Basic
                        && binding.origin == ftp.origin(&self.url)?,
                    "Invalid saved FTPS authentication binding"
                );
            }
        } else {
            ensure!(
                !crate::ftp::is_url(&self.url),
                "Missing saved FTP download state"
            );
        }
        if let Some(hls) = &self.hls {
            hls.validate()?;
            ensure!(
                self.url == hls.playlist.source
                    && self.plan.is_none()
                    && self.authentication.is_none()
                    && self.synchronization.is_none()
                    && self.expected_file.is_none(),
                "Invalid saved HLS download state"
            );
        }
        Ok(())
    }

    pub fn new(
        url: &str,
        name: Option<&str>,
        directory: PathBuf,
        request_id: String,
    ) -> Result<Self> {
        let url = validate_download_url(url)?;
        Self::for_url(&url, name, directory, request_id)
    }

    /// Only the Add download window makes these. A magnet link is not a download URL, so
    /// scripts, MCP and the command line can't add one. Browser requests first
    /// go through the desktop review and consent flow.
    pub fn new_torrent(
        link: &str,
        name: &str,
        directory: PathBuf,
        request_id: String,
        stage: crate::torrent::Stage,
    ) -> Result<Self> {
        let info_hash = crate::torrent::info_hash(link)?;
        let url = reqwest::Url::parse(link.trim())?;
        let mut job = Self::for_url(&url, Some(name), directory, request_id)?;
        job.torrent = Some(crate::torrent::State { info_hash, stage });
        Ok(job)
    }

    fn for_url(
        url: &reqwest::Url,
        name: Option<&str>,
        directory: PathBuf,
        request_id: String,
    ) -> Result<Self> {
        if request_id.is_empty() || request_id.len() > 128 {
            bail!("Invalid request identifier");
        }
        if !directory.is_absolute() {
            bail!("Choose an absolute download folder");
        }
        let from_url = url
            .path_segments()
            .and_then(|mut p| p.next_back())
            .unwrap_or("download");
        let decoded = percent_decode_str(from_url).decode_utf8_lossy();
        let supplied_name = name.filter(|s| !s.trim().is_empty());
        Ok(Self {
            id: Uuid::new_v4().to_string(),
            request_id,
            name: safe_filename(supplied_name.unwrap_or(&decoded)),
            server_name_pending: supplied_name.is_none(),
            source_page: None,
            browser_handoff: None,
            recovery_original_origin: None,
            link_fallback: None,
            public_only: false,
            single_connection: false,
            tiktok_player: None,
            tab_file: None,
            url: url.to_string(),
            directory,
            status: Status::Queued,
            quota_waiting: false,
            disk_wait: None,
            downloaded: 0,
            total: None,
            received_sha256: None,
            received_range_sha256: Vec::new(),
            range_prefixes: Vec::new(),
            plan: None,
            provider: None,
            hls: None,
            ftp: crate::ftp::State::new(url),
            torrent: None,
            remote: None,
            synchronization: None,
            integrity: crate::integrity::State::default(),
            expected_file: None,
            authentication: None,
            retry: crate::retry::State::default(),
            error: None,
            saved_path: None,
            created: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        })
    }
}
/// Download entry points may accept FTP. Browser, crawler and stream network
/// boundaries keep using validate_url so their HTTP-only scope never widens.
pub fn validate_download_url(value: &str) -> Result<reqwest::Url> {
    if crate::mega::is_url(value) {
        return crate::mega::canonical_url(value);
    }
    if crate::wetransfer::is_url(value) {
        return crate::wetransfer::canonical_url(value);
    }
    if !crate::ftp::is_url(value) {
        if reqwest::Url::parse(value.trim())
            .is_ok_and(|url| !matches!(url.scheme(), "http" | "https"))
        {
            bail!("Only HTTP, HTTPS, FTP and FTPS file downloads are supported");
        }
        return validate_url(value);
    }
    let url = reqwest::Url::parse(value.trim())?;
    let state = crate::ftp::State::new(&url).expect("FTP URL checked");
    state.validate(value.trim())?;
    Ok(url)
}
pub fn validate_url(value: &str) -> Result<reqwest::Url> {
    if value.len() > 16384 {
        bail!("The URL is too long");
    }
    let mut url = reqwest::Url::parse(value.trim())
        .map_err(|_| anyhow::anyhow!("Enter a complete http:// or https:// file URL"))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        bail!("Only HTTP and HTTPS downloads are supported");
    }
    if !url.username().is_empty() || url.password().is_some() {
        bail!("URLs containing usernames or passwords are not supported");
    }
    url.set_fragment(None);
    Ok(url)
}
/// The Referer a browser would send for a request made from `page`, reduced to
/// the page's origin: many file and video servers refuse requests without it.
/// Like a browser, nothing is sent from an HTTPS page to a plain HTTP server.
pub(crate) fn page_referer(page: &str, target: &reqwest::Url) -> Option<String> {
    let page = validate_url(page).ok()?;
    (page.scheme() == "http" || target.scheme() == "https")
        .then(|| format!("{}/", page.origin().ascii_serialization()))
}
/// Browser identity only, not an arbitrary header map. Reject controls, hidden
/// Unicode and oversized values before saving or constructing an HTTP request.
pub(crate) fn validate_browser_user_agent(value: Option<&str>) -> Result<()> {
    if let Some(value) = value {
        ensure!(
            !value.trim().is_empty()
                && value.len() <= 512
                && value.bytes().all(|b| (b' '..=b'~').contains(&b)),
            "Invalid browser User-Agent"
        );
    }
    Ok(())
}
mod filename;
pub use filename::safe_filename;
pub(crate) use filename::{destination_filename, is_safe_filename_hint};

#[cfg(test)]
mod range_plan_tests {
    use super::*;

    #[test]
    fn shortening_names_preserves_unicode_boundaries_and_device_name_protections() {
        let stem = "r".repeat(153);
        let name = format!("{stem}🎧🎧.wav");
        assert_eq!(safe_filename(&name), format!("{stem}🎧.wav"));
        for name in [
            format!("CON.{}", "a".repeat(200)),
            format!("CONsole.{}", "x".repeat(156)),
            ".env".into(),
        ] {
            let saved = safe_filename(&name);
            assert!(saved.encode_utf16().count() <= 160);
            assert!(!saved.starts_with("CON."));
            assert_eq!(safe_filename(&saved), saved);
        }
    }

    #[test]
    fn page_referer_is_the_page_origin_and_never_downgrades() {
        let target = |url: &str| reqwest::Url::parse(url).unwrap();
        for (page, url, expected) in [
            (
                "https://www.example.test/watch/1?session=secret#t=3",
                "https://cdn.example.test/v.mp4",
                Some("https://www.example.test/"),
            ),
            (
                "https://www.example.test:8443/watch",
                "https://cdn.example.test/v.mp4",
                Some("https://www.example.test:8443/"),
            ),
            (
                "http://www.example.test/watch",
                "https://cdn.example.test/v.mp4",
                Some("http://www.example.test/"),
            ),
            (
                "http://www.example.test/watch",
                "http://cdn.example.test/v.mp4",
                Some("http://www.example.test/"),
            ),
            // Like a browser: no Referer from an HTTPS page to plain HTTP.
            (
                "https://www.example.test/watch",
                "http://cdn.example.test/v.mp4",
                None,
            ),
            (
                "file:///C:/page.html",
                "https://cdn.example.test/v.mp4",
                None,
            ),
            ("not a url", "https://cdn.example.test/v.mp4", None),
        ] {
            assert_eq!(
                page_referer(page, &target(url)).as_deref(),
                expected,
                "{page} -> {url}"
            );
        }
    }

    fn plan(segments: Vec<Segment>) -> Plan {
        Plan {
            size: 12,
            etag: "\"stable\"".into(),
            final_url: "https://example.test/file".into(),
            segments,
        }
    }

    #[test]
    fn initial_ranges_cover_the_file_once_and_keep_the_remainder_in_the_last_part() {
        let new = |size, count| {
            Plan::new(
                size,
                "\"etag\"".into(),
                "https://example.test/file".into(),
                count,
            )
        };
        let plan = new(11, 3).unwrap();
        assert_eq!(plan.byte_order().unwrap(), [0, 1, 2]);
        let ranges: Vec<_> = plan
            .segments
            .iter()
            .map(|s| (s.start, s.end, s.byte_len()))
            .collect();
        assert_eq!(ranges, [(0, 2, 3), (3, 5, 3), (6, 10, 5)]);
        assert_eq!(new(1, 1).unwrap().segments[0].byte_len(), 1);
        assert_eq!(
            new(i64::MAX as u64, MAX_SEGMENTS)
                .unwrap()
                .byte_order()
                .unwrap()
                .len(),
            MAX_SEGMENTS
        );
        for (size, count) in [
            (0, 1),
            (1, 0),
            (2, 3),
            (1000, MAX_SEGMENTS + 1),
            (u64::MAX, 1),
        ] {
            assert!(new(size, count).is_err());
        }
    }

    #[test]
    fn legacy_arrays_round_trip_and_adaptive_layouts_fail_closed_for_old_readers() {
        let legacy = plan(vec![
            Segment { start: 0, end: 5 },
            Segment { start: 6, end: 11 },
        ]);
        let json = serde_json::to_value(&legacy).unwrap();
        assert!(json["segments"].is_array());
        let loaded: Plan = serde_json::from_value(json).unwrap();
        assert_eq!(loaded.byte_order().unwrap(), [0, 1]);
        let adaptive = plan(vec![
            Segment { start: 6, end: 11 },
            Segment { start: 0, end: 5 },
        ]);
        let mut json = serde_json::to_value(&adaptive).unwrap();
        assert_eq!(json["segments"]["version"], 2);
        assert!(serde_json::from_value::<Vec<Segment>>(json["segments"].clone()).is_err());
        let loaded: Plan = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(loaded.byte_order().unwrap(), [1, 0]);
        json["segments"]["version"] = 3.into();
        assert!(serde_json::from_value::<Plan>(json).is_err());
        let many = plan((0..12).map(|n| Segment { start: n, end: n }).collect());
        assert_eq!(
            serde_json::to_value(many).unwrap()["segments"]["version"],
            2
        );
    }

    #[test]
    fn saved_ranges_must_cover_exactly_once_with_bounded_arithmetic_and_part_count() {
        for segments in [
            vec![],
            vec![Segment { start: 1, end: 11 }],
            vec![Segment { start: 0, end: 10 }],
            vec![Segment { start: 0, end: 12 }],
            vec![Segment {
                start: 0,
                end: u64::MAX,
            }],
            vec![Segment { start: 0, end: 4 }, Segment { start: 6, end: 11 }],
            vec![Segment { start: 0, end: 6 }, Segment { start: 6, end: 11 }],
            vec![Segment { start: 0, end: 6 }, Segment { start: 7, end: 5 }],
            vec![Segment { start: 0, end: 11 }; MAX_SEGMENTS + 1],
        ] {
            assert!(plan(segments).byte_order().is_err());
        }
        for size in [0, u64::MAX] {
            let mut invalid = plan(vec![Segment { start: 0, end: 11 }]);
            invalid.size = size;
            assert!(invalid.byte_order().is_err());
        }
    }

    #[test]
    fn offline_range_checkpoint_requires_a_complete_validated_layout() {
        let mut job = Job::new(
            "https://example.test/file",
            None,
            std::env::temp_dir(),
            "test".into(),
        )
        .unwrap();
        job.plan = Some(plan(vec![
            Segment { start: 0, end: 5 },
            Segment { start: 6, end: 11 },
        ]));
        job.total = Some(12);
        job.downloaded = 12;
        let legacy: Job = serde_json::from_value(serde_json::to_value(&job).unwrap()).unwrap();
        assert!(!legacy.can_finalize_offline());
        job.received_range_sha256 = vec!["ab".repeat(32)];
        assert!(job.validate_persisted().is_err());
        job.received_range_sha256.push("xy".repeat(32));
        assert!(job.validate_persisted().is_err());
        job.received_range_sha256[1] = "cd".repeat(32);
        job.validate_persisted().unwrap();
        assert!(job.can_finalize_offline());
        job.downloaded -= 1;
        assert!(job.validate_persisted().is_err());
        job.downloaded += 1;
        job.plan.as_mut().unwrap().segments[0].end = 6;
        assert!(job.validate_persisted().is_err());
        job.plan = None;
        assert!(job.validate_persisted().is_err());
    }
}
