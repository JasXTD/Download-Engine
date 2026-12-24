//! Bounded static website copies. No browser sessions or downloaded scripts run.
mod css;
mod html;
mod network;
mod svg;

use anyhow::{Context, Result, ensure};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    time::Duration,
};
use tokio_util::sync::CancellationToken;

pub const MAX_PAGES: usize = 200;
pub const MAX_ASSETS: usize = 2_000;
pub const MAX_DEPTH: u8 = 5;
pub const MAX_MEGABYTES: usize = 500;
const MAX_TEXT_BYTES: usize = 20 * 1024 * 1024;
const MAX_ISSUES: usize = 200;
const MAX_REFERENCES: usize = 10_000;
/// Starts every saved text file, so that a browser reads it as UTF-8, as it was checked.
/// This comes before any encoding named in the file or in a link to it.
const UTF8_MARK: &[u8] = b"\xef\xbb\xbf";

#[derive(Clone, Debug)]
pub struct Config {
    pub url: String,
    pub destination: PathBuf,
    pub depth: u8,
    pub pages: usize,
    pub megabytes: usize,
    pub external_assets: bool,
    route: crate::proxy::Route,
}
impl Config {
    pub fn new(url: &str, destination: PathBuf, depth: u8, pages: usize) -> Result<Self> {
        let value = Self {
            url: url.into(),
            destination,
            depth,
            pages,
            megabytes: 100,
            external_assets: true,
            route: crate::proxy::Route::direct(),
        };
        value.validate()?;
        Ok(value)
    }
    pub fn with_proxy(mut self, store: &crate::store::Store) -> Result<Self> {
        self.route = crate::proxy::Route::load(store)?;
        Ok(self)
    }
    fn validate(&self) -> Result<Url> {
        ensure!(
            self.depth <= MAX_DEPTH,
            "Depth must be between 0 and {MAX_DEPTH}"
        );
        ensure!(
            (1..=MAX_PAGES).contains(&self.pages),
            "Page limit must be between 1 and {MAX_PAGES}"
        );
        ensure!(
            (1..=MAX_MEGABYTES).contains(&self.megabytes),
            "Size limit must be between 1 and {MAX_MEGABYTES} MB"
        );
        ensure!(
            self.destination.is_absolute(),
            "Choose an absolute destination folder"
        );
        crate::model::validate_url(&self.url)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    #[default]
    Finished,
    Cancelled,
    SizeLimit,
    TimeLimit,
}
impl StopReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::Finished => "Offline copy saved",
            Self::Cancelled => "Stopped — partial copy saved",
            Self::SizeLimit => "Size limit reached — partial copy saved",
            Self::TimeLimit => "Time limit reached — partial copy saved",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Issue {
    pub url: String,
    pub message: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedFile {
    pub url: String,
    pub path: String,
    pub bytes: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub folder: PathBuf,
    pub start_url: String,
    pub pages: usize,
    pub assets: usize,
    pub bytes: usize,
    pub stop: StopReason,
    pub issues: Vec<Issue>,
    pub issue_count: usize,
    pub interactive_pages: usize,
    pub files: Vec<SavedFile>,
}
impl Report {
    fn issue(&mut self, url: &Url, message: impl Into<String>) {
        self.issue_count += 1;
        if self.issues.len() < MAX_ISSUES {
            self.issues.push(Issue {
                url: url.to_string(),
                message: message.into(),
            });
        }
    }
    pub fn entry(&self) -> PathBuf {
        self.folder.join("index.html")
    }
}
#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub pages: usize,
    pub assets: usize,
    pub bytes: usize,
    pub current: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Page,
    Css,
    Asset,
}
struct Pending {
    url: Url,
    kind: Kind,
    depth: u8,
}
struct TextFile {
    url: Url,
    path: String,
    kind: Kind,
    text: String,
}

fn key(url: &Url) -> String {
    let mut url = url.clone();
    url.set_fragment(None);
    url.to_string()
}
fn filename(url: &Url, extension: &str) -> String {
    format!("{:x}.{extension}", Sha256::digest(key(url).as_bytes()))
}

/// Retain a handle to the output directory and the identities of entries we
/// created. A failed capture may share its destination with a sync client.
struct Output {
    path: PathBuf,
    directory: de_torrent::storage::Directory,
    created: Vec<(String, String)>,
    // Filesystems without a birth time can reuse an inode after its last unlink.
    #[cfg(unix)]
    pinned_inodes: Vec<std::fs::File>,
    keep: bool,
}
impl Output {
    fn create(parent: &Path, url: &Url) -> Result<Self> {
        std::fs::create_dir_all(parent).context("Cannot create the destination folder")?;
        // Keep ordinary Windows paths usable by Explorer and file associations;
        // canonicalize would add a verbatim \\?\ prefix. Remote URLs never
        // contribute path components, and this fresh child is exclusively ours.
        let parent = std::path::absolute(parent)?;
        let host = crate::model::safe_filename(url.host_str().unwrap_or("website"));
        let path = parent.join(format!(
            "{}-{}-{}",
            host.chars().take(60).collect::<String>(),
            jiff::ZonedDateTime::now().strftime("%Y%m%d-%H%M%S"),
            uuid::Uuid::new_v4().simple()
        ));
        let created = de_torrent::storage::Directory::create_new(&path)
            .context("Cannot create the offline copy folder")?;
        let id = created.identity()?;
        drop(created);
        let directory = de_torrent::storage::Directory::open_for_move(&path)?;
        directory.verify(&id)?;
        Ok(Self {
            path,
            directory,
            created: Vec::new(),
            #[cfg(unix)]
            pinned_inodes: Vec::new(),
            keep: false,
        })
    }
    fn write(&mut self, name: &str, data: &[u8]) -> Result<()> {
        use std::io::Write;
        let mut file = self
            .directory
            .create_file(Path::new(name))
            .context("Cannot save an offline file")?;
        self.created
            .push((name.to_owned(), de_torrent::storage::file_identity(&file)?));
        #[cfg(unix)]
        let pin = file.metadata()?.created().is_err();
        let written = file.write_all(data);
        #[cfg(unix)]
        if pin {
            self.pinned_inodes.push(file);
        }
        written?;
        Ok(())
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        if !self.keep {
            for (name, id) in &self.created {
                let _ = crate::download_file::delete_relative_file(
                    &self.directory,
                    Path::new(name),
                    |file| Ok(&de_torrent::storage::file_identity(file)? == id),
                );
            }
            // This removes only the original directory, and only when empty.
            let _ = crate::file_relocation::delete_owned(self.directory.handle(), &self.path);
        }
    }
}

struct Crawl {
    config: Config,
    origin: String,
    pending: VecDeque<Pending>,
    scheduled: HashSet<(String, Kind)>,
    omissions: Vec<(Url, String)>,
    page_count: usize,
    asset_count: usize,
    references: usize,
    report: Report,
}
impl Crawl {
    fn omit(&mut self, url: &Url, message: impl Into<String>) {
        self.omissions.push((url.clone(), message.into()));
    }

    fn schedule(&mut self, base: &Url, raw: &str, kind: Kind, depth: u8) {
        if raw.trim().is_empty() || raw.trim().starts_with("data:") {
            return;
        }
        if kind != Kind::Page && raw.trim().starts_with('#') {
            return;
        }
        let Ok(url) = base.join(raw.trim()) else {
            return;
        };
        let Ok(url) = crate::model::validate_url(url.as_str()) else {
            return;
        };
        // A clickable image can be rejected as a page but still be needed as an
        // asset. Deduplicate each use separately; successfully saved URLs remain
        // shared across all uses when the copy is finalized.
        let id = (key(&url), kind);
        if self.scheduled.contains(&id) {
            return;
        }
        if self.references >= MAX_REFERENCES {
            return;
        }
        self.references += 1;
        let same_origin = url.origin().ascii_serialization() == self.origin;
        let reason = if kind == Kind::Page {
            if !same_origin {
                Some("Link leaves the starting website")
            } else if depth > self.config.depth {
                Some("Link is beyond the selected depth")
            } else if !crate::website_grabber::possible_page(&url) {
                Some("Linked download is outside the offline page capture")
            } else if self.page_count >= self.config.pages {
                Some("Page limit reached")
            } else {
                None
            }
        } else if !same_origin && !self.config.external_assets {
            Some("Assets from other websites are disabled")
        } else if self.asset_count >= MAX_ASSETS {
            Some("Asset limit reached")
        } else {
            None
        };
        self.scheduled.insert(id);
        if let Some(reason) = reason {
            self.omit(&url, reason);
            return;
        }
        if kind == Kind::Page {
            self.page_count += 1;
        } else {
            self.asset_count += 1;
        }
        self.pending.push_back(Pending { url, kind, depth });
    }
}

/// Create an independently browsable static copy. Cancellation finalizes already
/// received pages and records missing resources; no download-queue rows are made.
pub async fn save(
    config: Config,
    cancel: CancellationToken,
    mut progress: impl FnMut(Progress),
) -> Result<Report> {
    let start = config.validate()?;
    ensure!(
        !cancel.is_cancelled(),
        "Offline capture cancelled before it started"
    );
    let mut output = Output::create(&config.destination, &start)?;
    let mut crawl = Crawl {
        origin: start.origin().ascii_serialization(),
        report: Report {
            folder: output.path.clone(),
            start_url: start.to_string(),
            pages: 0,
            assets: 0,
            bytes: 0,
            stop: StopReason::Finished,
            issues: Vec::new(),
            issue_count: 0,
            interactive_pages: 0,
            files: Vec::new(),
        },
        config,
        pending: VecDeque::from([Pending {
            url: start.clone(),
            kind: Kind::Page,
            depth: 0,
        }]),
        scheduled: HashSet::from([(key(&start), Kind::Page)]),
        omissions: Vec::new(),
        page_count: 1,
        asset_count: 0,
        references: 1,
    };
    let mut saved = HashMap::<String, String>::new();
    let mut texts = Vec::new();
    let mut text_bytes = 0usize;
    let mut network = network::Network::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(600);
    let mut pacing = tokio::time::interval(Duration::from_millis(75));
    pacing.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    while let Some(item) = crawl.pending.pop_front() {
        if saved.contains_key(&key(&item.url)) {
            continue;
        }
        progress(Progress {
            pages: crawl.report.pages,
            assets: crawl.report.assets,
            bytes: crawl.report.bytes,
            current: item.url.to_string(),
        });
        let result = tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                crawl.report.stop = StopReason::Cancelled;
                crawl.omit(&item.url, "Capture stopped before this resource was saved");
                break;
            },
            _ = tokio::time::sleep_until(deadline) => {
                crawl.report.stop = StopReason::TimeLimit;
                crawl.omit(&item.url, "Capture timed out before this resource was saved");
                break;
            },
            result = async {
                pacing.tick().await;
                tokio::time::timeout(Duration::from_secs(30), network.fetch(&item.url, item.kind, &start,
                    &crawl.config.route, &mut crawl.report.bytes, crawl.config.megabytes * 1024 * 1024)).await.context("Resource timed out")?
            } => result,
        };
        let mut resource = match result {
            Ok(resource) => resource,
            Err(error) => {
                crawl.omit(&item.url, format!("{error:#}"));
                if crawl.report.bytes >= crawl.config.megabytes * 1024 * 1024 {
                    crawl.report.stop = StopReason::SizeLimit;
                    break;
                }
                continue;
            }
        };
        if resource.extension == "svg" {
            match svg::sanitize(&resource.bytes) {
                Ok((bytes, changed)) => {
                    resource.bytes = [UTF8_MARK, &bytes].concat();
                    if changed {
                        crawl
                            .report
                            .issue(&item.url, "Interactive or external SVG content was omitted");
                    }
                }
                Err(error) => {
                    crawl.omit(&item.url, format!("Cannot save static SVG: {error}"));
                    continue;
                }
            }
        }
        if let Some(path) = saved.get(&key(&resource.url)).cloned() {
            saved.insert(key(&item.url), path);
            continue;
        }
        // A redirect's canonical page may link to itself. Reserve that alias
        // before collecting links so it does not consume another page slot.
        crawl.scheduled.insert((key(&resource.url), item.kind));
        let path = if key(&item.url) == key(&start) {
            "index.html".into()
        } else {
            filename(&resource.url, &resource.extension)
        };
        if item.kind != Kind::Asset {
            let bytes = resource.bytes.as_slice();
            let bytes = bytes.strip_prefix(UTF8_MARK).unwrap_or(bytes);
            let text = match std::str::from_utf8(bytes) {
                Ok(text) => text.to_owned(),
                Err(_) => {
                    crawl.omit(&item.url, "Only UTF-8 HTML and CSS are supported");
                    continue;
                }
            };
            if text_bytes + text.len() > MAX_TEXT_BYTES {
                crawl.omit(&item.url, "The 20 MB HTML/CSS limit was reached");
                crawl.report.stop = StopReason::SizeLimit;
                break;
            }
            text_bytes += text.len();
            let references = if item.kind == Kind::Page {
                html::rewrite(&text, &resource.url, |base, raw, kind| {
                    crawl.schedule(base, raw, kind, item.depth + u8::from(kind == Kind::Page));
                    raw.to_string()
                })
                .map(|(_, interactive)| interactive)
            } else {
                css::rewrite(&text, |raw, kind| {
                    crawl.schedule(&resource.url, raw, kind, item.depth);
                    raw.to_string()
                })
                .map(|_| false)
            };
            match references {
                Ok(interactive) => {
                    crawl.report.interactive_pages += usize::from(interactive);
                }
                Err(error) => {
                    crawl.omit(&item.url, format!("Cannot rewrite this resource: {error}"));
                    continue;
                }
            }
            let bytes = text.len();
            texts.push(TextFile {
                url: resource.url.clone(),
                path: path.clone(),
                kind: item.kind,
                text,
            });
            crawl.report.files.push(SavedFile {
                url: resource.url.to_string(),
                path: path.clone(),
                bytes,
            });
        } else {
            output.write(&path, &resource.bytes)?;
            crawl.report.files.push(SavedFile {
                url: resource.url.to_string(),
                path: path.clone(),
                bytes: resource.bytes.len(),
            });
        }
        if item.kind == Kind::Page {
            crawl.report.pages += 1;
        } else {
            crawl.report.assets += 1;
        }
        saved.insert(key(&item.url), path.clone());
        saved.insert(key(&resource.url), path);
    }
    if crawl.references >= MAX_REFERENCES {
        crawl
            .report
            .issue(&start, "The link inspection limit was reached");
    }
    while let Some(pending) = crawl.pending.pop_front() {
        if !saved.contains_key(&key(&pending.url)) {
            crawl.omit(&pending.url, "Capture ended before this resource was saved");
        }
    }
    // A URL may have failed in one context and later succeeded in another (for
    // example an extensionless stylesheet linked from both <a> and <link>).
    // Report only URLs that remain unavailable in the finished copy.
    for (url, message) in crawl.omissions {
        if !saved.contains_key(&key(&url)) {
            crawl.report.issue(&url, message);
        }
    }
    ensure!(
        saved.contains_key(&key(&start)),
        "The starting page could not be saved. {}",
        crawl
            .report
            .issues
            .first()
            .map(|i| i.message.as_str())
            .unwrap_or("The operation was stopped before a page was received.")
    );
    let resolve = |base: &Url, raw: &str, kind: Kind| -> String {
        if kind != Kind::Page && raw.trim().is_empty() {
            return "data:,".into();
        }
        if kind != Kind::Page && raw.trim().starts_with('#') {
            return raw.to_string();
        }
        if kind != Kind::Page && raw.trim().starts_with("data:") {
            return raw.to_string();
        }
        let Ok(url) = base.join(raw.trim()) else {
            return missing(kind).into();
        };
        saved
            .get(&key(&url))
            .map(|path| {
                let mut path = path.clone();
                if let Some(fragment) = url.fragment() {
                    path.push('#');
                    path.push_str(fragment);
                }
                path
            })
            .unwrap_or_else(|| missing(kind).into())
    };
    for file in texts {
        let rewritten = if file.kind == Kind::Page {
            html::rewrite(&file.text, &file.url, resolve)?.0
        } else {
            css::rewrite(&file.text, |raw, kind| resolve(&file.url, raw, kind))?
        };
        let bytes = [UTF8_MARK, rewritten.as_bytes()].concat();
        output.write(&file.path, &bytes)?;
        if let Some(saved_file) = crawl
            .report
            .files
            .iter_mut()
            .find(|saved| saved.path == file.path)
        {
            saved_file.bytes = bytes.len();
        }
    }
    output.write("report.html", report_html(&crawl.report).as_bytes())?;
    output.write("report.json", &serde_json::to_vec_pretty(&crawl.report)?)?;
    #[cfg(unix)]
    de_torrent::storage::Directory::open(&output.path)?.verify(&output.directory.identity()?)?;
    output.keep = true;
    progress(Progress {
        pages: crawl.report.pages,
        assets: crawl.report.assets,
        bytes: crawl.report.bytes,
        current: String::new(),
    });
    Ok(crawl.report)
}
fn missing(kind: Kind) -> &'static str {
    if kind == Kind::Page {
        "report.html"
    } else {
        "data:,"
    }
}
fn report_html(report: &Report) -> String {
    let mut text = format!(
        "<!doctype html><html><head><meta charset=utf-8><title>Offline copy report</title><style>body{{font:16px system-ui;max-width:900px;margin:40px auto;padding:20px;line-height:1.6}}li{{overflow-wrap:anywhere;margin:12px 0}}small{{color:#555}}</style></head><body><h1>{}</h1><p><a href=index.html>Open saved website</a></p><p>{} pages · {} assets · {} reported omissions</p><p>This is a static copy. Scripts, forms, embedded pages and live services are disabled. Links beyond the chosen depth, external pages and missing resources cannot be opened offline. Their links lead here. Original-site links below require an internet connection.</p><p>Start: {}</p><h2>Saved pages and assets</h2><ul>",
        report.stop.label(),
        report.pages,
        report.assets,
        report.issue_count,
        html::escape(&report.start_url)
    );
    for file in &report.files {
        text.push_str(&format!(
            "<li><a href=\"{}\">{}</a></li>",
            html::escape(&file.path),
            html::escape(&file.url)
        ));
    }
    text.push_str("</ul><h2>Omissions and failures</h2><ul>");
    for issue in &report.issues {
        text.push_str(&format!("<li>{}<br><small>{}</small><br><a rel=\"noreferrer noopener\" href=\"{}\">Open original online</a></li>", html::escape(&issue.message), html::escape(&issue.url), html::escape(&issue.url)));
    }
    text.push_str(&format!(
        "</ul><p>Showing {} of {} notes. Raw details are in report.json.</p></body></html>",
        report.issues.len(),
        report.issue_count
    ));
    text
}

#[cfg(test)]
mod output_tests {
    use super::*;

    #[test]
    fn failed_capture_removes_only_the_entries_it_created() {
        let parent = tempfile::tempdir().unwrap();
        let mut output =
            Output::create(parent.path(), &Url::parse("https://example.org").unwrap()).unwrap();
        let folder = output.path.clone();
        output.write("page.html", b"page").unwrap();
        output.write("image.png", b"image").unwrap();
        let moved = parent.path().join("moved.png");
        std::fs::rename(folder.join("image.png"), &moved).unwrap();
        std::fs::write(folder.join("image.png"), b"other").unwrap();
        std::fs::write(folder.join("notes"), b"notes").unwrap();
        assert!(output.write("notes", b"capture").is_err());
        drop(output);
        assert!(!folder.join("page.html").exists());
        assert_eq!(std::fs::read(moved).unwrap(), b"image");
        assert_eq!(std::fs::read(folder.join("image.png")).unwrap(), b"other");
        assert_eq!(std::fs::read(folder.join("notes")).unwrap(), b"notes");
    }

    #[cfg(unix)]
    #[test]
    fn cleanup_stays_with_the_open_directory_if_its_name_moves() {
        let parent = tempfile::tempdir().unwrap();
        let mut output =
            Output::create(parent.path(), &Url::parse("https://example.org").unwrap()).unwrap();
        let path = output.path.clone();
        output.write("index.html", b"page").unwrap();
        let original = parent.path().join("moved");
        std::fs::rename(&path, &original).unwrap();
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("index.html"), b"keep").unwrap();
        drop(output);
        assert_eq!(std::fs::read(path.join("index.html")).unwrap(), b"keep");
        assert!(!original.join("index.html").exists());
    }
}
