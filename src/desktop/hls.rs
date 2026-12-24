use super::*;
use anyhow::Context;
use download_engine::hls::{self as service, Inspection, Playlist};
use std::sync::mpsc;
use tokio_util::sync::CancellationToken;
mod dialog;

type Incoming = (String, String, Option<String>, bool);
#[derive(Default)]
pub(super) struct Requests {
    reading: Option<background_io::Task<Option<Incoming>>>,
    ready: Option<Incoming>,
    acknowledge: Option<background_io::Task<()>>,
}

enum Loaded {
    Inspection(Inspection, Option<String>),
    Preview(
        Playlist,
        Option<download_engine::youtube::Selection>,
        Option<download_engine::bilibili::Selection>,
        Option<download_engine::tiktok::Selection>,
    ),
    /// A site reader found several items or direct files for the video list.
    Found(download_engine::browser_video::Review),
}
struct Task {
    inspecting: bool,
    cancel: CancellationToken,
    result: mpsc::Receiver<anyhow::Result<Loaded>>,
    progress: mpsc::Receiver<download_engine::youtube::ShortRetry>,
    retry: Option<download_engine::youtube::ShortRetry>,
}
impl Drop for Task {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}
struct SavedVideo {
    job: Job,
    remaining: Option<download_engine::browser_video::Review>,
    resolution: anyhow::Result<Option<[u32; 2]>>,
}

pub(super) struct State {
    store: Store,
    url: String,
    editing: Option<String>,
    pub(super) stream_review: Option<(super::browser_video::State, usize)>,
    inspection: Option<Inspection>,
    selected: usize,
    chosen_resolution: Option<[u32; 2]>,
    // Retain this video's duration while a different quality is loading.
    duration_ms: Option<u64>,
    advanced_open: bool,
    audio_selected: usize,
    preview: Option<Playlist>,
    name: String,
    suggested_name: String,
    folder: String,
    queue: String,
    receipt: String,
    task: Option<Task>,
    saving: Option<background_io::Task<SavedVideo>>,
    error: Option<String>,
    title: Option<String>,
    youtube_selection: Option<download_engine::youtube::Selection>,
    bilibili_selection: Option<download_engine::bilibili::Selection>,
    tiktok_selection: Option<download_engine::tiktok::Selection>,
    start_on_poll: bool,
    /// The browser page a detected stream came from (sent as Referer).
    page: Option<String>,
    user_agent: Option<String>,
    browser_relay: Option<download_engine::browser_relay::Session>,
    fallback_urls: Vec<String>,
    public_only: bool,
    /// The browser's own findings for a site page, kept until the site reader
    /// either works or fails; then they are offered instead.
    fallback: Option<super::browser_video::State>,
    reader_failed: Option<String>,
    retry_post: Option<String>,
    opening_post: Option<background_io::Task<()>>,
    found: Option<download_engine::browser_video::Review>,
}
fn resolution(variant: &service::Variant) -> Option<[u32; 2]> {
    let (w, h) = variant.resolution?;
    (w > 0 && h > 0).then_some([w.min(h), w.max(h)])
}

fn initial_quality(variants: &[service::Variant], preferred: Option<[u32; 2]>) -> usize {
    // Prefer an exact match, then the same quality (e.g. 720p) at another
    // aspect ratio. Ties and missing resolutions follow the reader's order.
    variants
        .iter()
        .enumerate()
        .filter(|(_, v)| v.unsupported.is_none())
        .min_by_key(|(_, v)| match (preferred, resolution(v)) {
            (Some(want), Some(size)) if size == want => 0,
            (Some(want), Some(size)) if size[0] == want[0] => 1,
            _ => 2,
        })
        .map_or(0, |(index, _)| index)
}

impl State {
    fn can_go_back(&self) -> bool {
        self.stream_review
            .as_ref()
            .is_some_and(|(state, _)| state.only_stream().is_none())
    }
    pub(super) fn failed_browser_post(&self) -> Option<&str> {
        self.retry_post.as_deref().filter(|_| {
            self.error.is_some()
                && self.editing.is_none()
                && self.task.is_none()
                && self.preview.is_none()
                && self.inspection.is_none()
                && self.saving.is_none()
        })
    }

    #[cfg(test)]
    pub(super) fn saving(&self) -> bool {
        self.saving.is_some()
    }
    fn new(url: &str, queue: &str, store: Store) -> Self {
        Self {
            store,
            url: url.into(),
            editing: None,
            stream_review: None,
            inspection: None,
            selected: 0,
            chosen_resolution: None,
            duration_ms: None,
            advanced_open: false,
            audio_selected: 0,
            preview: None,
            name: String::new(),
            suggested_name: String::new(),
            folder: String::new(),
            queue: queue.into(),
            receipt: Uuid::new_v4().to_string(),
            task: None,
            saving: None,
            error: None,
            title: None,
            youtube_selection: None,
            bilibili_selection: None,
            tiktok_selection: None,
            start_on_poll: false,
            page: None,
            user_agent: None,
            browser_relay: None,
            fallback_urls: Vec::new(),
            public_only: false,
            fallback: None,
            reader_failed: None,
            retry_post: None,
            opening_post: None,
            found: None,
        }
    }
    fn start(&mut self, inspect: bool) {
        // Dropping the old receiver and cancellation token prevents a superseded
        // quality/audio result from becoming the review the user can enqueue.
        self.invalidate_preview();
        let token = CancellationToken::new();
        let cancel = token.clone();
        let (sender, result) = mpsc::channel();
        let (updates, progress) = mpsc::channel();
        let url = self.url.clone();
        let page = self.page.clone();
        let user_agent = self.user_agent.clone();
        let browser_relay = self.browser_relay.clone();
        let public_only = self.public_only;
        let fallback_urls = self.fallback_urls.clone();
        let store = self.store.clone();
        let inspection = self.inspection.clone();
        let selected = self.selected;
        let audio_selected = self.audio_selected;
        if inspect {
            self.inspection = None;
            self.chosen_resolution = None;
            self.duration_ms = None;
            self.advanced_open = false;
            self.title = None;
            self.name.clear();
            self.suggested_name.clear();
        }
        self.task = Some(Task {
            inspecting: inspect,
            cancel: token,
            result,
            progress,
            retry: None,
        });
        let language = download_engine::i18n::current();
        std::thread::spawn(move || {
            use download_engine::diagnostics::{
                self, Details, Event, Failure, Level, NativeAction,
            };
            let _language = download_engine::i18n::scope(language);
            if !inspect {
                diagnostics::record(
                    Level::Info,
                    Event::VideoLookupStarted,
                    Details {
                        action: Some(NativeAction::PreviewVideo),
                        ..Default::default()
                    },
                );
            }
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(anyhow::Error::from)
                .and_then(|runtime| {
                    runtime.block_on(async {
                        let route = download_engine::proxy::Route::load(&store)?;
                        if inspect {
                            if !fallback_urls.is_empty()
                                || user_agent.is_some()
                                || browser_relay.is_some()
                            {
                                service::inspect_browser_relay_via(
                                    &url,
                                    &fallback_urls,
                                    service::BrowserContext {
                                        page: page.as_deref(),
                                        user_agent: user_agent.as_deref(),
                                        relay: browser_relay.as_ref(),
                                    },
                                    public_only,
                                    &cancel,
                                    route,
                                )
                                .await
                                .map(|i| Loaded::Inspection(i, None))
                            } else if public_only {
                                service::inspect_candidates_via(
                                    &url,
                                    &[],
                                    page.as_deref(),
                                    true,
                                    &cancel,
                                    route,
                                )
                                .await
                                .map(|i| Loaded::Inspection(i, None))
                            } else if download_engine::youtube::is_url(&url) {
                                download_engine::youtube::inspect_with_progress(
                                    &url,
                                    &cancel,
                                    route,
                                    Some(&updates),
                                )
                                .await
                                .map(|video| {
                                    Loaded::Inspection(video.inspection, Some(video.title))
                                })
                            } else if download_engine::bilibili::is_url(&url) {
                                download_engine::bilibili::inspect_via(&url, &cancel, route)
                                    .await
                                    .map(|video| {
                                        Loaded::Inspection(video.inspection, Some(video.title))
                                    })
                            } else if download_engine::tiktok::is_url(&url) {
                                download_engine::tiktok::inspect_via(&url, &cancel, route)
                                    .await
                                    .map(|video| {
                                        Loaded::Inspection(video.inspection, Some(video.title))
                                    })
                            } else if download_engine::twitch::is_url(&url) {
                                // Twitch qualities are ordinary HLS playlists from here on.
                                download_engine::twitch::inspect_via(&url, &cancel, route)
                                    .await
                                    .map(|video| {
                                        Loaded::Inspection(video.inspection, Some(video.title))
                                    })
                            } else if let Some(reader) = store.site_reader_for(&url)? {
                                // The user's own site reader; its page is the Referer.
                                let found = download_engine::script_automation::read_page(
                                    &store, &reader.id, &url, &cancel,
                                )
                                .await?;
                                if let Some(stream) = found.single_stream() {
                                    service::inspect_reader_via(&stream.url, &url, &cancel, route)
                                        .await
                                        .map(|i| Loaded::Inspection(i, found.title.clone()))
                                } else {
                                    anyhow::ensure!(
                                        !found.items.is_empty(),
                                        "{}",
                                        tf!(
                                            "{name} found no videos on this page",
                                            name = reader.name
                                        )
                                    );
                                    found.review(&url).map(Loaded::Found)
                                }
                            } else {
                                service::inspect_page_via(&url, page.as_deref(), &cancel, route)
                                    .await
                                    .map(|i| Loaded::Inspection(i, None))
                            }
                        } else {
                            let inspection = inspection.as_ref().ok_or_else(|| {
                                anyhow::anyhow!(tr("Load the video qualities first"))
                            })?;
                            if !inspection.public_only
                                && download_engine::youtube::is_url(&inspection.source)
                            {
                                download_engine::youtube::preview_via(
                                    inspection,
                                    selected,
                                    audio_selected,
                                    &cancel,
                                    route,
                                )
                                .await
                                .map(|p| Loaded::Preview(p.playlist, Some(p.selection), None, None))
                            } else if !inspection.public_only
                                && download_engine::bilibili::is_url(&inspection.source)
                            {
                                download_engine::bilibili::preview_via(
                                    inspection,
                                    selected,
                                    audio_selected,
                                    &cancel,
                                    route,
                                )
                                .await
                                .map(|p| Loaded::Preview(p.playlist, None, Some(p.selection), None))
                            } else if !inspection.public_only
                                && download_engine::tiktok::is_url(&inspection.source)
                            {
                                // One MP4 file per quality: the listing already has everything.
                                download_engine::tiktok::preview(inspection, selected).map(|p| {
                                    Loaded::Preview(p.playlist, None, None, Some(p.selection))
                                })
                            } else {
                                service::preview_with_audio_via(
                                    inspection,
                                    selected,
                                    audio_selected,
                                    &cancel,
                                    route,
                                )
                                .await
                                .map(|p| Loaded::Preview(p, None, None, None))
                            }
                        }
                    })
                });
            if !inspect {
                diagnostics::record(
                    if result.is_ok() {
                        Level::Info
                    } else {
                        Level::Warn
                    },
                    if result.is_ok() {
                        Event::VideoLookupSucceeded
                    } else {
                        Event::VideoLookupFailed
                    },
                    Details {
                        action: Some(NativeAction::PreviewVideo),
                        failure: result.as_ref().err().map(Failure::error),
                        ..Default::default()
                    },
                );
            }
            let _ = sender.send(result);
        });
    }
    fn invalidate_preview(&mut self) {
        self.retry_post = None;
        self.opening_post = None;
        self.task = None;
        self.preview = None;
        self.youtube_selection = None;
        self.bilibili_selection = None;
        self.tiktok_selection = None;
        self.error = None;
    }
    fn set_preview(&mut self, playlist: Playlist) {
        let stem = self
            .title
            .clone()
            .or_else(|| {
                validate_url(&self.url).ok().and_then(|url| {
                    url.path_segments()
                        .and_then(|mut parts| parts.next_back())
                        .map(str::to_owned)
                })
            })
            .unwrap_or_else(|| "video".into());
        let stem = if self.title.is_some() {
            stem.as_str()
        } else {
            std::path::Path::new(&stem)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("video")
        };
        // Leave room for the extension within the model's Windows UTF-16 limit.
        let mut units = 0;
        let stem: String = stem
            .chars()
            .take_while(|c| {
                units += c.len_utf16();
                units <= 150
            })
            .collect();
        let stem =
            stem.trim_end_matches(|c: char| c == '.' || (c.is_whitespace() && !c.is_control()));
        let stem = if stem.is_empty() { "download" } else { stem };
        // Supply the real extension so a dot in a long title never becomes its extension.
        let suggested_name = download_engine::model::safe_filename(&format!(
            "{stem}.{}",
            playlist.output_extension()
        ));
        if self.name.is_empty() || self.name == self.suggested_name {
            self.name.clone_from(&suggested_name);
        } else if let Some((stem, extension)) = self.name.rsplit_once('.')
            && std::path::Path::new(&self.suggested_name)
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|old| old.eq_ignore_ascii_case(extension))
            && !extension.eq_ignore_ascii_case(playlist.output_extension())
        {
            // Keep a custom title when a new selection changes the output container.
            self.name = format!("{stem}.{}", playlist.output_extension());
        }
        self.suggested_name = suggested_name;
        self.receipt = Uuid::new_v4().to_string();
        self.duration_ms = Some(playlist.duration_ms);
        self.preview = Some(playlist);
    }
    fn poll(&mut self, preferred: Option<[u32; 2]>) {
        if let Some(result) = self
            .opening_post
            .as_mut()
            .and_then(background_io::Task::poll)
        {
            self.opening_post = None;
            if let Err(error) = result {
                self.error = Some(format!("{error:#}"));
            }
        }
        if self.start_on_poll {
            self.start_on_poll = false;
            self.start(true);
        }
        let Some(task) = &mut self.task else {
            return;
        };
        if let Some(retry) = task.progress.try_iter().last() {
            task.retry = Some(retry);
        }
        let inspecting = task.inspecting;
        let result = match task.result.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(anyhow::anyhow!(tr(
                "Video preview worker stopped. Try again."
            ))),
        };
        self.task = None;
        match result {
            Ok(Loaded::Inspection(inspection, title)) => {
                self.title = title;
                self.selected = initial_quality(&inspection.variants, preferred);
                self.audio_selected = inspection
                    .variants
                    .get(self.selected)
                    .map_or(0, service::Variant::default_audio);
                if let Some(playlist) = inspection.playlist.clone() {
                    self.set_preview(playlist);
                }
                self.inspection = Some(inspection);
                if self.preview.is_none()
                    && self.inspection.as_ref().is_some_and(|i| {
                        i.variants
                            .get(self.selected)
                            .is_some_and(|v| v.unsupported.is_none())
                    })
                {
                    self.start(false);
                }
            }
            Ok(Loaded::Preview(playlist, youtube, bilibili, tiktok)) => {
                self.set_preview(playlist);
                self.youtube_selection = youtube;
                self.bilibili_selection = bilibili;
                self.tiktok_selection = tiktok;
            }
            Ok(Loaded::Found(review)) => self.found = Some(review),
            Err(error)
                if inspecting
                    && self.fallback.is_some()
                    && !error.is::<download_engine::tiktok::PostRestricted>() =>
            {
                self.reader_failed = Some(format!("{error:#}"));
            }
            Err(error) => self.error = Some(format!("{error:#}")),
        }
    }
}
impl Desktop {
    #[cfg(test)]
    pub(super) fn hls_requests_pending(&self) -> bool {
        self.hls_requests.reading.is_some() || self.hls_requests.acknowledge.is_some()
    }
    #[cfg(any(test, feature = "screenshot"))]
    pub(super) fn youtube_sample(&mut self, mode: &str) {
        self.hls_audio_sample(true);
        let draft = self.hls.as_mut().unwrap();
        draft.url = "https://www.youtube.com/watch?v=YE7VzlLtp-4".into();
        draft.title = Some("Big Buck Bunny".into());
        let media = |tag, suffix: &str| {
            format!(
                "https://manifest.googlevideo.com/api/manifest/hls_playlist/id/fixture/itag/{tag}/{suffix}"
            )
        };
        let inspection = draft.inspection.as_mut().unwrap();
        inspection.source.clone_from(&draft.url);
        for (i, variant) in inspection.variants.iter_mut().enumerate() {
            variant.url = media(95 - i, "file/index.m3u8");
            for (i, audio) in variant.audio.iter_mut().enumerate() {
                audio.url = Some(media(234 - i, "file/index.m3u8"));
            }
        }
        let mut preview = draft.preview.take().unwrap();
        preview.source.clone_from(&draft.url);
        preview.url.clone_from(&inspection.variants[0].url);
        for (i, part) in preview.parts.iter_mut().enumerate() {
            part.url = media(95, &format!("gosq/{i}/file/segment.ts"));
        }
        let audio = preview.audio.as_mut().unwrap();
        audio.url = media(234, "file/index.m3u8");
        audio.format = service::Format::PackedAac;
        for (i, part) in audio.parts.iter_mut().enumerate() {
            part.url = media(234, &format!("gosq/{i}/file/segment.aac"));
        }
        draft.youtube_selection = Some(download_engine::youtube::Selection {
            video_id: "YE7VzlLtp-4".into(),
            video_itag: 95,
            audio_itag: Some(234),
            audio_name: Some("English".into()),
            audio_language: Some("en".into()),
            resolution: inspection.variants[0].resolution,
            codecs: inspection.variants[0].codecs.clone(),
        });
        draft.set_preview(preview);
        if mode != "youtube-preview" {
            draft.preview = None;
            draft.youtube_selection = None;
        }
        if mode == "youtube-error" {
            draft.inspection = None;
            draft.title = None;
            draft.error=Some(tr("YouTube requires sign-in, an age check, or a browser verification for this video. This extractor supports public videos without sign-in.").into());
        }
    }
    #[cfg(any(test, feature = "screenshot"))]
    pub(super) fn hls_sample(&mut self, preview: bool) {
        self.open_hls("https://example.com/video/master.m3u8");
        let Some(draft) = &mut self.hls else {
            return;
        };
        let variants = [(1920, 1080, 4_500_000), (1280, 720, 2_000_000)]
            .into_iter()
            .map(|(w, h, bandwidth)| service::Variant {
                url: format!("https://example.com/video/{h}.m3u8"),
                bandwidth,
                resolution: Some((w, h)),
                codecs: "avc1.640028, mp4a.40.2".into(),
                unsupported: None,
                audio: Vec::new(),
            })
            .collect::<Vec<_>>();
        let playlist = Playlist {
            public_only: false,
            source: draft.url.clone(),
            url: variants[0].url.clone(),
            quality: variants[0].label(),
            bandwidth: Some(4_500_000),
            duration_ms: 180_000,
            sequence: 0,
            format: service::Format::TransportStream,
            parts: (0..30)
                .map(|i| service::Part {
                    url: format!("https://example.com/video/{i}.ts"),
                    range: None,
                    initialization: false,
                })
                .collect(),
            audio: None,
            dash: None,
        };
        draft.inspection = Some(Inspection {
            user_agent: None,
            browser_relay: None,
            public_only: false,
            source: draft.url.clone(),
            variants,
            playlist: None,
            dash: None,
            tiktok: None,
            page: None,
        });
        if preview {
            draft.set_preview(playlist);
            draft.name = "Sample video.ts".into();
        }
    }
    #[cfg(any(test, feature = "screenshot"))]
    pub(super) fn hls_audio_sample(&mut self, preview: bool) {
        self.hls_sample(preview);
        let draft = self.hls.as_mut().unwrap();
        for variant in &mut draft.inspection.as_mut().unwrap().variants {
            variant.audio = [(tr("English"), "en"), (tr("Spanish"), "es")]
                .into_iter()
                .map(|(name, language)| service::AudioRendition {
                    name: name.into(),
                    language: Some(language.into()),
                    url: Some(format!("https://example.com/audio/{language}.m3u8")),
                    is_default: language == "en",
                })
                .collect();
        }
        if let Some(playlist) = &mut draft.preview {
            playlist.audio = Some(service::AudioTrack {
                name: tr("English").into(),
                language: Some("en".into()),
                url: "https://example.com/audio/en.m3u8".into(),
                duration_ms: playlist.duration_ms,
                sequence: 41,
                format: service::Format::TransportStream,
                parts: (0..30)
                    .map(|i| service::Part {
                        url: format!("https://example.com/audio/{i}.ts"),
                        range: None,
                        initialization: false,
                    })
                    .collect(),
            });
            draft.name = "Sample video.mp4".into();
        }
    }
    #[cfg(any(test, feature = "screenshot"))]
    pub(super) fn dash_sample(&mut self, preview: bool) {
        self.hls_audio_sample(preview);
        let draft = self.hls.as_mut().unwrap();
        draft.url = "https://example.com/video/main.mpd".into();
        draft
            .inspection
            .as_mut()
            .unwrap()
            .source
            .clone_from(&draft.url);
        if let Some(playlist) = &mut draft.preview {
            playlist.source.clone_from(&draft.url);
            playlist.url.clone_from(&draft.url);
            playlist.format = service::Format::FragmentedMp4;
            playlist.parts.insert(
                0,
                service::Part {
                    url: "https://example.com/video/init.mp4".into(),
                    range: None,
                    initialization: true,
                },
            );
            let audio = playlist.audio.as_mut().unwrap();
            audio.url.clone_from(&draft.url);
            audio.format = service::Format::FragmentedMp4;
            audio.parts.insert(
                0,
                service::Part {
                    url: "https://example.com/audio/init.mp4".into(),
                    range: None,
                    initialization: true,
                },
            );
            playlist.dash = Some(download_engine::dash::Selection {
                video: "0/1080p".into(),
                audio: Some("1/en".into()),
                video_offset_us: 0,
                audio_offset_us: 0,
                video_index: None,
                audio_index: None,
            });
        }
    }
    pub(super) fn open_hls(&mut self, url: &str) {
        if self.dialog.is_some() {
            return;
        }
        self.hls = Some(State::new(url, &self.queue_id, self.store.clone()));
        self.dialog = Some(Dialog::Hls);
    }
    /// Looks up a downloaded video again, under the page and network rules it was found with.
    pub(super) fn reopen_video(&mut self, job: &Job) {
        self.open_hls(&job.url);
        if let Some(draft) = &mut self.hls {
            draft.page.clone_from(&job.source_page);
            draft.public_only = job
                .hls
                .as_ref()
                .is_some_and(|video| video.playlist.public_only);
        }
    }
    pub(super) fn poll_hls_requests(&mut self, ctx: &egui::Context) {
        if let Some(result) = self
            .hls_requests
            .acknowledge
            .as_mut()
            .and_then(background_io::Task::poll)
        {
            self.hls_requests.acknowledge = None;
            if let Err(error) = result {
                self.notice = Some(Notice::error(tf!(
                    "Cannot acknowledge HLS preview: {error}",
                    error = error
                )));
            }
        }
        if let Some(result) = self
            .hls_requests
            .reading
            .as_mut()
            .and_then(background_io::Task::poll)
        {
            self.hls_requests.reading = None;
            match result {
                Ok(incoming) => self.hls_requests.ready = incoming,
                Err(error) => {
                    self.notice = Some(Notice::error(tf!(
                        "Cannot read HLS previews: {error}",
                        error = error
                    )))
                }
            }
        }
        if self.dialog.is_some() {
            return;
        }
        if let Some((id, url, page, reader)) = self.hls_requests.ready.take() {
            if reader {
                self.open_browser_stream(&url, &self.queue_id.clone(), None);
            } else {
                self.open_hls(&url);
                if let Some(draft) = &mut self.hls {
                    draft.public_only = page.is_none();
                    draft.page = page;
                }
            }
            let store = self.store.clone();
            match background_io::Task::spawn(Some(ctx.clone()), move || {
                store.acknowledge_hls_preview(&id)
            }) {
                Ok(task) => self.hls_requests.acknowledge = Some(task),
                Err(error) => self.notice = Some(Notice::error(error.to_string())),
            }
            self.show_window(ctx);
            return;
        }
        if self.hls_requests.reading.is_some()
            || self.hls_requests.acknowledge.is_some()
            || self.hls_request_check.elapsed() < Duration::from_secs(1)
        {
            return;
        }
        self.hls_request_check = Instant::now();
        let store = self.store.clone();
        match background_io::Task::spawn(Some(ctx.clone()), move || {
            store
                .next_hls_preview()?
                .map(|(id, url, page)| {
                    let reader = download_engine::hls::is_site_video(&url)
                        || store.site_reader_for(&url)?.is_some();
                    Ok((id, url, page, reader))
                })
                .transpose()
        }) {
            Ok(task) => self.hls_requests.reading = Some(task),
            Err(error) => self.notice = Some(Notice::error(error.to_string())),
        }
    }
    pub(super) fn open_browser_stream(&mut self, url: &str, queue: &str, folder: Option<&str>) {
        self.open_page_stream(url, None, queue, folder);
    }
    /// A stream the browser found on `page`, whose origin is sent as the Referer.
    pub(super) fn open_page_stream(
        &mut self,
        url: &str,
        page: Option<&str>,
        queue: &str,
        folder: Option<&str>,
    ) {
        self.open_hls(url);
        if let Some(draft) = &mut self.hls {
            draft.page = page.map(str::to_owned);
            draft.queue = queue.into();
            draft.folder = folder.unwrap_or("").into();
            draft.start_on_poll = true;
        }
    }
    pub(super) fn open_review_stream(
        &mut self,
        item: download_engine::browser_video::Item,
        context: service::BrowserContext<'_>,
        queue: &str,
        folder: Option<&str>,
        public_only: bool,
    ) {
        self.open_page_stream(&item.url, context.page, queue, folder);
        if let Some(draft) = &mut self.hls {
            draft.fallback_urls = item.fallback_urls;
            draft.public_only = public_only;
            draft.user_agent = context.user_agent.map(str::to_owned);
            draft.browser_relay = context.relay.cloned();
        }
    }
    /// Read a site page with its built-in reader; if that fails, show what the
    /// browser itself detected on the page instead.
    pub(super) fn open_site_video(
        &mut self,
        fallback: super::browser_video::State,
        url: &str,
        queue: &str,
    ) {
        self.open_browser_stream(url, queue, None);
        if let Some(draft) = &mut self.hls {
            draft.fallback = Some(fallback);
        }
    }
    pub(super) fn close_hls(&mut self) {
        if self
            .hls
            .as_ref()
            .is_some_and(|draft| draft.saving.is_some())
        {
            return;
        }
        if let Some(draft) = self.hls.take()
            && let Some(state) = draft
                .fallback
                .or_else(|| draft.stream_review.map(|(state, _)| state))
        {
            self.discard_browser_video(state);
        }
        self.dialog = None;
    }
    fn add_hls(&mut self) {
        let Some(draft) = &mut self.hls else {
            return;
        };
        if draft.task.is_some() || draft.saving.is_some() {
            return;
        }
        let Some(preview) = draft.preview.clone() else {
            return;
        };
        let folder = (!draft.folder.trim().is_empty()).then(|| PathBuf::from(draft.folder.trim()));
        let store = self.store.clone();
        let youtube = draft.youtube_selection.clone();
        let bilibili = draft.bilibili_selection.clone();
        let tiktok = draft.tiktok_selection.clone();
        use download_engine::browser_video::ReviewChoice;
        let choice = if let Some((state, index)) = &draft.stream_review {
            Some(ReviewChoice::Stream {
                id: state.review_id().to_owned(),
                index: *index,
                files: state.checked_files(),
            })
        } else {
            draft
                .fallback
                .as_ref()
                .map(|state| ReviewChoice::Page(state.review_id().to_owned()))
        };
        let inspection = draft.inspection.clone();
        let name = draft.name.clone();
        let queue = draft.queue.clone();
        // The same receipt survives a failed attempt, including a lost reply.
        let receipt = draft.receipt.clone();
        let resolution = draft
            .chosen_resolution
            .filter(|&size| Some(size) != self.interface.video_resolution);
        draft.error = None;
        match background_io::Task::spawn(self.background_io.context.clone(), move || {
            use service::VideoPreview;
            let video = if let Some(selection) = &youtube {
                VideoPreview::YouTube(&preview, selection)
            } else if let Some(selection) = &bilibili {
                VideoPreview::Bilibili(&preview, selection)
            } else if let Some(selection) = &tiktok {
                VideoPreview::TikTok(&preview, selection)
            } else {
                VideoPreview::Stream(
                    inspection.as_ref().context("Missing video inspection")?,
                    &preview,
                )
            };
            let (job, remaining) = store.enqueue_video_preview(
                video,
                &name,
                folder.as_deref(),
                &queue,
                &receipt,
                choice,
            )?;
            // A preference failure must never invite retrying an already saved job.
            let resolution = resolution
                .map(|size| store.remember_video_resolution(size).map(|()| size))
                .transpose();
            Ok(SavedVideo {
                job,
                remaining,
                resolution,
            })
        }) {
            Ok(task) => draft.saving = Some(task),
            Err(error) => draft.error = Some(format!("{error:#}")),
        }
    }

    pub(super) fn poll_hls_save(&mut self) {
        let Some(draft) = &mut self.hls else {
            return;
        };
        let Some(result) = draft.saving.as_mut().and_then(background_io::Task::poll) else {
            return;
        };
        draft.saving = None;
        match result {
            Ok(SavedVideo {
                job,
                remaining,
                resolution,
            }) => {
                // The queue transaction has already retired the stream. Do not
                // dismiss the preserved files or a held tab offer a second time.
                let files =
                    remaining
                        .zip(draft.stream_review.take())
                        .map(|(review, (mut state, _))| {
                            state.show_remaining_files(review);
                            state
                        });
                self.queue_id.clone_from(&draft.queue);
                self.hls = None;
                self.dialog = files.as_ref().map(|_| Dialog::BrowserVideo);
                self.browser_video = files;
                self.expect_added_status(&job.id);
                self.set_selection(Some(job.id));
                self.view = View::Downloads;
                self.filter = Filter::All;
                self.search.clear();
                self.category = None;
                self.notice = match resolution {
                    Ok(value) => {
                        if let Some(size) = value {
                            self.interface.video_resolution = Some(size);
                        }
                        None
                    }
                    Err(error) => Some(Notice::error(tf!(
                        "Cannot save interface settings: {error}",
                        error = error
                    ))),
                };
                self.force_refresh();
            }
            Err(error) => draft.error = Some(format!("{error:#}")),
        }
    }
    pub(super) fn hls_dialog(&mut self, ctx: &egui::Context, p: Palette) {
        self.poll_hls_save();
        let Some(draft) = &mut self.hls else {
            if self.dialog == Some(Dialog::Hls) {
                self.dialog = None;
            }
            return;
        };
        draft.poll(self.interface.video_resolution);
        if let Some(error) = draft.reader_failed.take()
            && let Some(mut fallback) = draft.fallback.take()
        {
            if fallback.offer_after_reader_failure(&draft.url) {
                self.close_hls();
                self.open_browser_findings(fallback, Some(&error));
            } else {
                draft.retry_post = fallback.clicked_post().map(str::to_owned);
                draft.error = Some(error);
                self.discard_browser_video(fallback);
                ctx.request_repaint();
            }
            return;
        }
        if let Some(review) = draft.found.take() {
            // The reader's list replaces the browser's own findings.
            let queue = draft.queue.clone();
            self.close_hls();
            self.open_found_videos(review, &queue);
            return;
        }
        use super::video_dialog::Action;
        let action = draft.render(
            ctx,
            p,
            &mut self.folder_picker,
            &self.queues,
            &self.background_io.starts,
        );
        if draft.task.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        match action {
            Action::Close => self.close_hls(),
            Action::Link if draft.editing.is_some() => {
                draft.editing = None;
                ctx.request_repaint();
            }
            Action::Link if draft.can_go_back() => {
                self.browser_video = draft.stream_review.take().map(|(state, _)| state);
                self.close_hls();
                self.dialog = Some(Dialog::BrowserVideo);
            }
            Action::Link => {
                draft.editing = Some(draft.url.clone());
                ctx.request_repaint();
                if draft.task.is_some() {
                    draft.invalidate_preview();
                    draft.error =
                        Some(tr("Preview cancelled. Choose a quality or retry when ready.").into());
                }
            }
            Action::Cancel if draft.task.is_some() => {
                draft.invalidate_preview();
                draft.error =
                    Some(tr("Preview cancelled. Choose a quality or retry when ready.").into());
            }
            Action::Cancel => self.close_hls(),
            Action::Submit if draft.editing.is_none() && draft.preview.is_some() => self.add_hls(),
            Action::Submit | Action::Retarget => {
                let address = draft.editing.take().map(|s| s.trim().to_owned());
                let changed = action == Action::Retarget
                    || address.as_ref().is_some_and(|url| url != &draft.url);
                if let Some(address) = address {
                    draft.url = address;
                }
                // Never carry a browser's original context or receipt to a typed URL.
                let stale = if changed {
                    draft.invalidate_preview();
                    draft.page = None;
                    draft.user_agent = None;
                    draft.browser_relay = None;
                    draft.public_only = false;
                    draft.fallback_urls.clear();
                    draft.inspection = None;
                    draft.title = None;
                    draft
                        .fallback
                        .take()
                        .or_else(|| draft.stream_review.take().map(|(state, _)| state))
                } else {
                    None
                };
                if action == Action::Submit {
                    draft.start(draft.inspection.is_none() || draft.preview.is_some());
                }
                if let Some(stale) = stale {
                    self.discard_browser_video(stale);
                }
                ctx.request_repaint();
            }
            Action::None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::interaction_tests::{click, fixture, frame, text_rect};
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    };

    struct PreviewServer {
        base: String,
        fail: Arc<AtomicBool>,
        requests: Arc<Mutex<Vec<String>>>,
        stop: CancellationToken,
        worker: Option<std::thread::JoinHandle<()>>,
    }
    impl PreviewServer {
        fn new() -> Self {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let base = format!("http://{}", listener.local_addr().unwrap());
            let stop = CancellationToken::new();
            let fail = Arc::new(AtomicBool::new(false));
            let requests = Arc::new(Mutex::new(Vec::new()));
            let (cancel, failing, seen) = (stop.clone(), fail.clone(), requests.clone());
            let worker = std::thread::spawn(move || {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async move {
                    let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                    loop {
                        let (mut socket, _) = tokio::select! {
                            _ = cancel.cancelled() => break,
                            incoming = listener.accept() => incoming.unwrap(),
                        };
                        let (cancel, failing, seen) = (cancel.clone(), failing.clone(), seen.clone());
                        tokio::spawn(async move {
                            let mut request = Vec::new();
                            let mut bytes = [0; 1024];
                            while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                                let n = socket.read(&mut bytes).await.unwrap();
                                if n == 0 { return; }
                                request.extend_from_slice(&bytes[..n]);
                                assert!(request.len() <= 8192);
                            }
                            let request = String::from_utf8(request).unwrap();
                            let path = request.split_whitespace().nth(1).unwrap();
                            seen.lock().unwrap().push(path.to_owned());
                            if path == "/slow.m3u8" {
                                cancel.cancelled().await;
                                return;
                            }
                            let master = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"English\",LANGUAGE=\"en\",DEFAULT=YES,AUTOSELECT=YES,URI=\"en.m3u8\"\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"Spanish\",LANGUAGE=\"es\",DEFAULT=NO,AUTOSELECT=YES,URI=\"es.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=4500000,RESOLUTION=1920x1080,AUDIO=\"a\"\nhigh.m3u8\n";
                            let body = match path {
                                "/master.m3u8" => format!("{master}#EXT-X-STREAM-INF:BANDWIDTH=2000000,RESOLUTION=1280x720,AUDIO=\"a\"\nlow.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360,AUDIO=\"a\"\nslow.m3u8\n"),
                                "/one.m3u8" => master.into(),
                                "/high.m3u8" | "/low.m3u8" | "/en.m3u8" | "/es.m3u8" | "/direct.m3u8" => "#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXTINF:2,\npart.ts\n#EXT-X-ENDLIST\n".into(),
                                _ => panic!("Unexpected preview request: {path}"),
                            };
                            let status = if failing.load(Ordering::SeqCst) { "503 Service Unavailable" } else { "200 OK" };
                            let response = format!("HTTP/1.1 {status}\r\nContent-Type: application/vnd.apple.mpegurl\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                            // A replacement selection may have cancelled this connection.
                            let _ = socket.write_all(response.as_bytes()).await;
                        });
                    }
                });
            });
            Self {
                base,
                fail,
                requests,
                stop,
                worker: Some(worker),
            }
        }
        fn url(&self, path: &str) -> String {
            format!("{}{path}", self.base)
        }
    }
    impl Drop for PreviewServer {
        fn drop(&mut self) {
            self.stop.cancel();
            self.worker.take().unwrap().join().unwrap();
        }
    }
    fn finish_preview(app: &mut Desktop) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let draft = app.hls.as_mut().unwrap();
            draft.poll(app.interface.video_resolution);
            if draft.task.is_none() {
                break;
            }
            assert!(Instant::now() < deadline, "Local preview did not finish");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn assert_visible(output: &egui::FullOutput, size: egui::Vec2, label: &str) {
        let rect = text_rect(output, label);
        assert!(
            egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect),
            "{label} outside {size:?}"
        );
        assert!(
            output.shapes.iter().any(
                |shape| matches!(&shape.shape, egui::epaint::Shape::Text(text)
            if text.galley.job.text.trim() == label && shape.clip_rect.contains_rect(rect))
            ),
            "{label} is clipped: {rect:?}; clips: {:?}",
            output.shapes.iter().filter_map(|shape| matches!(&shape.shape, egui::epaint::Shape::Text(text) if text.galley.job.text.trim() == label).then_some(shape.clip_rect)).collect::<Vec<_>>()
        );
    }

    fn assert_cannot_queue(app: &mut Desktop, ctx: &egui::Context) {
        let output = frame(app, ctx, egui::vec2(1080., 800.), vec![]);
        assert!(!output.shapes.iter().any(
            |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text=="Add to queue")
        ));
        app.add_hls();
        assert!(!app.hls.as_ref().unwrap().saving());
    }

    #[test]
    fn change_link_can_go_back_without_losing_the_review() {
        let (_temp, mut app, ctx) = fixture();
        app.youtube_sample("youtube-preview");
        let original = app.hls.as_ref().unwrap().receipt.clone();
        click(&mut app, &ctx, "Change link");
        assert_eq!(
            app.hls.as_ref().unwrap().editing.as_deref(),
            Some("https://www.youtube.com/watch?v=YE7VzlLtp-4")
        );
        app.hls.as_mut().unwrap().editing = Some("https://example.com/other.m3u8".into());
        click(&mut app, &ctx, "Back");
        let draft = app.hls.as_ref().unwrap();
        assert!(draft.preview.is_some() && draft.youtube_selection.is_some());
        assert_eq!(draft.receipt, original);
        assert!(draft.editing.is_none());
        assert_eq!(app.dialog, Some(Dialog::Hls));
        // The centered modal grows from one row back to the full form.
        let screen = egui::vec2(1080., 800.);
        for _ in 0..4 {
            frame(&mut app, &ctx, screen, vec![]);
        }
        let full = frame(&mut app, &ctx, screen, vec![]);
        assert_visible(&full, screen, "Advanced");
        click(&mut app, &ctx, "Advanced");
        for _ in 0..4 {
            frame(&mut app, &ctx, screen, vec![]);
        }
        let output = frame(&mut app, &ctx, screen, vec![]);
        assert_visible(&output, screen, "Browse…");
        assert_visible(
            &output,
            screen,
            "Public finished streams only · Separate audio merges without re-encoding.",
        );
        assert!(app.store.list().unwrap().is_empty());
    }

    #[test]
    fn short_redirect_progress_belongs_to_the_active_lookup_and_can_be_stopped() {
        let (_temp, mut app, ctx) = fixture();
        app.open_hls("https://www.youtube.com/shorts/cn1k-M5U5kc");
        let (events, progress) = mpsc::channel();
        let (_tx, result) = mpsc::channel();
        let cancel = CancellationToken::new();
        app.hls.as_mut().unwrap().task = Some(Task {
            inspecting: true,
            cancel: cancel.clone(),
            progress,
            retry: None,
            result,
        });
        events
            .send(download_engine::youtube::ShortRetry {
                attempt: 2,
                total: 3,
                deadline: Instant::now() + Duration::from_secs(5),
            })
            .unwrap();
        let screen = egui::vec2(860., 600.);
        frame(&mut app, &ctx, screen, vec![]);
        let output = frame(&mut app, &ctx, screen, vec![]);
        for text in [
            "YouTube redirected this Short",
            "Stop retrying",
            "Change link",
        ] {
            assert_visible(&output, screen, text);
        }
        click(&mut app, &ctx, "Stop retrying");
        assert!(cancel.is_cancelled());
        let draft = app.hls.as_ref().unwrap();
        assert!(draft.task.is_none() && draft.preview.is_none());
        assert_cannot_queue(&mut app, &ctx);
    }

    #[test]
    fn quality_buttons_compare_sizes_without_requesting_other_streams() {
        let (_temp, mut app, ctx) = fixture();
        app.youtube_sample("youtube-preview");
        let screen = egui::vec2(860., 600.);
        for _ in 0..4 {
            frame(&mut app, &ctx, screen, vec![]);
        }
        let output = frame(&mut app, &ctx, screen, vec![]);
        for (quality, size) in [("1080p", "~96.6 MB"), ("720p", "~42.9 MB")] {
            assert_visible(&output, screen, size);
            let label = text_rect(&output, quality);
            let hint = text_rect(&output, size);
            assert!(hint.center().distance(label.center()) < 100.0);
            assert!(!hint.intersects(label));
        }
        let draft = app.hls.as_mut().unwrap();
        assert!(draft.task.is_none());
        draft.inspection.as_mut().unwrap().variants[1].bandwidth = 0;
        let output = frame(&mut app, &ctx, screen, vec![]);
        assert_visible(&output, screen, "720p");
        assert!(
            !output
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t)
            if matches!(t.galley.job.text.as_str(), "~42.9 MB" | "~0 B")))
        );
    }

    #[test]
    fn many_qualities_fit_with_sizes_and_audio_at_minimum_width() {
        let (_temp, mut app, ctx) = fixture();
        app.youtube_sample("youtube-preview");
        let draft = app.hls.as_mut().unwrap();
        let variants = &mut draft.inspection.as_mut().unwrap().variants;
        for (width, height, bandwidth) in [
            (3840, 2160, 24_000_000),
            (2560, 1440, 12_000_000),
            (854, 480, 1_200_000),
            (640, 360, 800_000),
            (426, 240, 500_000),
        ] {
            let mut v = variants[0].clone();
            v.resolution = Some((width, height));
            v.bandwidth = bandwidth;
            variants.push(v);
        }
        let screen = egui::vec2(860., 600.);
        for _ in 0..4 {
            frame(&mut app, &ctx, screen, vec![]);
        }
        let output = frame(&mut app, &ctx, screen, vec![]);
        let mut seen = Vec::new();
        for label in [
            "1080p",
            "720p",
            "2160p",
            "1440p",
            "480p",
            "360p",
            "240p",
            "~96.6 MB",
            "~42.9 MB",
            "~515.0 MB",
            "~257.5 MB",
            "~25.7 MB",
            "~17.2 MB",
            "~10.7 MB",
            "Audio track",
            "Advanced",
            "Add to queue",
        ] {
            assert_visible(&output, screen, label);
            let rect = text_rect(&output, label);
            assert!(
                !seen.iter().any(|other| rect.intersects(*other)),
                "overlap at {label}"
            );
            seen.push(rect);
        }
    }

    #[test]
    fn advanced_starts_closed_on_each_new_review() {
        let (_temp, mut app, ctx) = fixture();
        let screen = egui::vec2(1080., 800.);
        app.hls_sample(true);
        click(&mut app, &ctx, "Advanced");
        for _ in 0..4 {
            frame(&mut app, &ctx, screen, vec![]);
        }
        assert_visible(&frame(&mut app, &ctx, screen, vec![]), screen, "Browse…");
        app.close_hls();
        app.hls_sample(true);
        for _ in 0..4 {
            frame(&mut app, &ctx, screen, vec![]);
        }
        let output = frame(&mut app, &ctx, screen, vec![]);
        assert_visible(&output, screen, "Advanced");
        assert!(
            !output
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t)
            if t.galley.job.text == "Browse…"))
        );
    }

    #[test]
    fn preferred_quality_matches_dimensions_instead_of_menu_position() {
        let (_temp, mut app, _ctx) = fixture();
        app.hls_sample(false);
        let variants = &mut app
            .hls
            .as_mut()
            .unwrap()
            .inspection
            .as_mut()
            .unwrap()
            .variants;
        let preferred = Some([720, 1280]);
        variants[1].resolution = Some((720, 1280));
        let mut narrower = variants[1].clone();
        narrower.resolution = Some((960, 720));
        variants.insert(1, narrower);
        assert_eq!(initial_quality(variants, preferred), 2);
        variants[2].unsupported = Some("Unavailable".into());
        assert_eq!(initial_quality(variants, preferred), 1);
        variants[1].resolution = None;
        assert_eq!(initial_quality(variants, preferred), 0);
        assert_eq!(initial_quality(variants, None), 0);
        assert_eq!(initial_quality(&[], preferred), 0);
    }

    #[test]
    fn failed_queue_and_failed_preference_writes_have_separate_outcomes() {
        let (_temp, mut app, ctx) = fixture();
        app.store.set_queue_running(MAIN_QUEUE, false).unwrap();
        app.refresh_and_wait();
        app.hls_sample(true);
        click(&mut app, &ctx, "1080p");
        app.hls.as_mut().unwrap().queue = "missing-queue".into();
        app.add_hls();
        app.wait_for_io();
        assert!(app.hls.as_ref().unwrap().error.is_some());
        assert!(app.store.list().unwrap().is_empty());
        assert_eq!(
            app.store.interface_preferences().unwrap().video_resolution,
            None
        );

        crate::desktop::fixture_database::open(app.store.paths.data.join("queue.sqlite3"))
            .unwrap()
            .execute_batch("CREATE TRIGGER reject_quality BEFORE UPDATE ON interface_preferences BEGIN SELECT RAISE(ABORT, 'fixture preference rejected'); END;")
            .unwrap();
        app.hls.as_mut().unwrap().queue = MAIN_QUEUE.into();
        app.add_hls();
        app.wait_for_io();
        assert!(app.hls.is_none());
        assert_eq!(app.store.list().unwrap().len(), 1);
        assert_eq!(app.interface.video_resolution, None);
        assert!(
            app.notice
                .as_ref()
                .unwrap()
                .contains("fixture preference rejected")
        );
    }

    #[test]
    fn only_queued_quality_choices_change_the_next_review() {
        let server = PreviewServer::new();
        let (_temp, mut app, ctx) = fixture();
        app.store.set_queue_running(MAIN_QUEUE, false).unwrap();
        app.refresh_and_wait();
        let open = |app: &mut Desktop, path: &str| {
            app.open_browser_stream(&server.url(path), MAIN_QUEUE, None);
            finish_preview(app);
            app.hls.as_ref().unwrap().selected
        };
        assert_eq!(open(&mut app, "/master.m3u8"), 0);
        click(&mut app, &ctx, "720p");
        finish_preview(&mut app);
        click(&mut app, &ctx, "Add to queue");
        assert_eq!(app.store.list().unwrap().len(), 1);
        assert_eq!(app.interface.video_resolution, Some([720, 1280]));
        app.interface = app.store.interface_preferences().unwrap();
        assert_eq!(app.interface.video_resolution, Some([720, 1280]));
        assert_eq!(open(&mut app, "/one.m3u8"), 0);
        click(&mut app, &ctx, "Add to queue");
        assert_eq!(open(&mut app, "/master.m3u8"), 1);
        click(&mut app, &ctx, "1080p");
        finish_preview(&mut app);
        app.close_hls();
        assert_eq!(open(&mut app, "/master.m3u8"), 1);
        assert!(
            app.hls
                .as_ref()
                .unwrap()
                .preview
                .as_ref()
                .unwrap()
                .url
                .ends_with("/low.m3u8")
        );
    }

    #[test]
    fn portrait_quality_keeps_distinct_encodings_and_the_exact_selection() {
        let (_temp, mut app, ctx) = fixture();
        app.hls_sample(false);
        let draft = app.hls.as_mut().unwrap();
        let variants = &mut draft.inspection.as_mut().unwrap().variants;
        variants[0].resolution = Some((1080, 1920));
        let mut alternate = variants[0].clone();
        alternate.url = "http://127.0.0.1:9/alternative.m3u8".into();
        alternate.codecs = "av01".into();
        let name = format!("{} · #3", alternate.label());
        variants.push(alternate);
        let first = variants[0].label();
        click(&mut app, &ctx, "Advanced");
        click(&mut app, &ctx, &first);
        click(&mut app, &ctx, &name);
        let screen = egui::vec2(1080., 800.);
        let output = frame(&mut app, &ctx, screen, vec![]);
        assert_eq!(
            output
                .shapes
                .iter()
                .filter(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text=="1080p"))
                .count(),
            1
        );
        assert_eq!(app.hls.as_ref().unwrap().selected, 2);
        assert_eq!(
            app.hls.as_ref().unwrap().chosen_resolution,
            Some([1080, 1920])
        );
        assert!(app.hls.as_ref().unwrap().advanced_open);
        assert!(app.store.list().unwrap().is_empty());
    }

    #[test]
    fn selecting_quality_starts_preview_without_a_second_click() {
        let (_temp, mut app, ctx) = fixture();
        app.hls_sample(false);
        let draft = app.hls.as_mut().unwrap();
        let inspection = draft.inspection.as_mut().unwrap();
        inspection.source = "http://127.0.0.1:9/master.m3u8".into();
        for variant in &mut inspection.variants {
            variant.url = "http://127.0.0.1:9/video.m3u8".into();
        }
        click(&mut app, &ctx, "720p");
        assert!(
            app.hls.as_ref().unwrap().task.is_some(),
            "Selecting quality must start its preview"
        );
        assert!(app.store.list().unwrap().is_empty());
    }

    #[test]
    fn browser_alternatives_stay_with_the_selected_url_and_are_cleared_by_manual_edit() {
        let (_temp, mut app, ctx) = fixture();
        let url = "https://cdndirector.dailymotion.com/cdn/manifest/video/xbv5ovm.m3u8";
        let alternative = "https://vod.dmcdn.net/cloud/fmp4/717461554/h264_aac_hd/1/manifest.m3u8";
        app.open_review_stream(
            download_engine::browser_video::Item {
                url: url.into(),
                fallback_urls: vec![alternative.into()],
                filename: "video.m3u8".into(),
                label: "Video".into(),
                kind: download_engine::browser_video::Kind::Hls,
                size: None,
            },
            service::BrowserContext {
                page: Some("https://www.dailymotion.com/video/xbv5ovm"),
                user_agent: Some("Mozilla/5.0 (Test browser)"),
                relay: None,
            },
            MAIN_QUEUE,
            None,
            false,
        );
        let draft = app.hls.as_mut().unwrap();
        assert_eq!(draft.fallback_urls, [alternative]);
        assert_eq!(
            draft.user_agent.as_deref(),
            Some("Mozilla/5.0 (Test browser)")
        );
        assert!(draft.start_on_poll);
        draft.start_on_poll = false; // The UI test must not contact a live site.
        click(&mut app, &ctx, url);
        frame(
            &mut app,
            &ctx,
            egui::vec2(1280.0, 860.0),
            vec![egui::Event::Text("x".into())],
        );
        let draft = app.hls.as_ref().unwrap();
        assert!(draft.fallback_urls.is_empty() && draft.page.is_none());
        assert!(draft.user_agent.is_none());
        assert!(draft.task.is_none());
        assert!(app.store.list().unwrap().is_empty());
        app.close_hls();
        assert!(app.hls.is_none());
    }

    #[test]
    fn initial_preview_handles_single_quality_and_direct_playlists_without_downloading() {
        let server = PreviewServer::new();
        for path in ["/one.m3u8", "/direct.m3u8"] {
            let (_temp, mut app, _ctx) = fixture();
            app.open_browser_stream(&server.url(path), MAIN_QUEUE, None);
            finish_preview(&mut app);
            let draft = app.hls.as_ref().unwrap();
            assert!(draft.preview.is_some(), "{:?}", draft.error);
            assert_eq!(draft.preview.as_ref().unwrap().duration_ms, 2000);
            assert!(app.store.list().unwrap().is_empty());
        }
        let paths = server.requests.lock().unwrap();
        assert!(paths.iter().any(|p| p == "/high.m3u8"));
        assert!(paths.iter().any(|p| p == "/en.m3u8"));
        assert!(paths.iter().all(|p| p.ends_with(".m3u8")));
    }

    #[test]
    fn browser_identity_survives_native_review_quality_selection_and_queue_save() {
        let server = PreviewServer::new();
        let (_temp, mut app, ctx) = fixture();
        app.store.set_queue_running(MAIN_QUEUE, false).unwrap();
        let agent = "Mozilla/5.0 (Offline desktop test browser)";
        app.store
            .request_browser_video_review(
                &format!("video:{}", Uuid::new_v4()),
                &download_engine::browser_video::Review {
                    user_agent: Some(agent.into()),
                    tiktok_post_fallback: None,
                    tiktok_playing_post: None,
                    offered_file: None,
                    browser_relay: None,
                    single_connection: false,
                    public_only: false,
                    page_url: server.url("/watch"),
                    page_title: "Offline fixture".into(),
                    truncated: false,
                    items: vec![download_engine::browser_video::Item {
                        url: server.url("/direct.m3u8"),
                        fallback_urls: Vec::new(),
                        filename: "video.ts".into(),
                        label: "Fixture stream".into(),
                        kind: download_engine::browser_video::Kind::Hls,
                        size: None,
                    }],
                },
            )
            .unwrap();
        app.poll_browser_video_requests(&ctx);
        app.wait_for_io();
        // The review holds one stream, so its quality picker opens without the list.
        assert_eq!(app.dialog, Some(Dialog::Hls));
        finish_preview(&mut app);
        assert_eq!(
            app.hls
                .as_ref()
                .unwrap()
                .inspection
                .as_ref()
                .unwrap()
                .user_agent
                .as_deref(),
            Some(agent)
        );
        app.add_hls();
        app.wait_for_io();
        let jobs = app.store.list().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(
            jobs[0].hls.as_ref().unwrap().user_agent.as_deref(),
            Some(agent)
        );
    }

    #[test]
    fn changing_output_container_preserves_a_custom_filename_stem() {
        let (_temp, mut app, _ctx) = fixture();
        app.hls_audio_sample(true);
        let draft = app.hls.as_mut().unwrap();
        let merged = draft.preview.clone().unwrap();
        draft.name.clear();
        draft.set_preview(merged.clone());
        draft.name = "My custom video.mp4".into();
        let mut video_only = merged.clone();
        video_only.audio = None;
        draft.set_preview(video_only);
        assert_eq!(draft.name, "My custom video.ts");
        draft.set_preview(merged);
        assert_eq!(draft.name, "My custom video.mp4");
    }

    #[test]
    fn automatic_preview_can_retry_after_failure_or_cancel_and_skips_unsupported_quality() {
        let server = PreviewServer::new();
        let (_temp, mut app, ctx) = fixture();
        app.open_browser_stream(&server.url("/master.m3u8"), MAIN_QUEUE, None);
        finish_preview(&mut app);
        let labels: Vec<_> = app
            .hls
            .as_ref()
            .unwrap()
            .inspection
            .as_ref()
            .unwrap()
            .variants
            .iter()
            .map(|v| v.label())
            .collect();
        server.fail.store(true, Ordering::SeqCst);
        click(&mut app, &ctx, "720p");
        finish_preview(&mut app);
        let draft = app.hls.as_ref().unwrap();
        assert!(draft.preview.is_none());
        assert!(draft.error.as_ref().unwrap().contains("503"));
        assert_cannot_queue(&mut app, &ctx);
        assert!(app.store.list().unwrap().is_empty());
        server.fail.store(false, Ordering::SeqCst);
        click(&mut app, &ctx, "Try again");
        finish_preview(&mut app);
        assert_eq!(
            app.hls.as_ref().unwrap().preview.as_ref().unwrap().quality,
            labels[1]
        );
        click(&mut app, &ctx, "360p");
        let old = app
            .hls
            .as_ref()
            .unwrap()
            .task
            .as_ref()
            .unwrap()
            .cancel
            .clone();
        click(&mut app, &ctx, "Cancel reading");
        assert!(old.is_cancelled());
        assert!(app.hls.as_ref().unwrap().preview.is_none());
        click(&mut app, &ctx, "Try again");
        assert!(app.hls.as_ref().unwrap().task.is_some());
        click(&mut app, &ctx, "1080p");
        finish_preview(&mut app);
        assert!(app.hls.as_ref().unwrap().error.is_none());
        let variant = &mut app
            .hls
            .as_mut()
            .unwrap()
            .inspection
            .as_mut()
            .unwrap()
            .variants[1];
        variant.unsupported = Some("Unsupported fixture codec".into());
        click(&mut app, &ctx, "720p");
        let draft = app.hls.as_ref().unwrap();
        assert!(draft.task.is_none());
        assert!(draft.preview.is_none());
        assert!(app.store.list().unwrap().is_empty());
    }

    #[test]
    fn suggested_video_names_keep_empty_and_reserved_titles_safe() {
        let (_temp, mut app, _ctx) = fixture();
        app.youtube_sample("youtube-preview");
        let draft = app.hls.as_mut().unwrap();
        let preview = draft.preview.clone().unwrap();
        for (title, expected) in [
            ("  ...  ", "download.mp4"),
            ("Part. One.\u{2003}", "Part. One.mp4"),
            ("NUL", "_NUL.mp4"),
        ] {
            draft.title = Some(title.into());
            draft.name.clear();
            draft.set_preview(preview.clone());
            assert_eq!(draft.name, expected);
        }
    }

    #[test]
    fn youtube_review_uses_the_title_and_saves_only_the_explicitly_reviewed_choice() {
        let (_temp, mut app, ctx) = fixture();
        let now = jiff::Timestamp::now().as_second();
        app.store
            .schedule_queue(MAIN_QUEUE, now + 3600, now)
            .unwrap();
        app.refresh_and_wait();
        app.youtube_sample("youtube-preview");
        let draft = app.hls.as_mut().unwrap();
        draft.title = Some(format!("Title. With dots {}", "界".repeat(170)));
        draft.name.clear();
        draft.set_preview(draft.preview.clone().unwrap());
        assert!(draft.name.starts_with("Title. With dots"));
        assert!(draft.name.ends_with(".mp4"));
        assert!(draft.name.encode_utf16().count() <= 160);
        assert_eq!(
            download_engine::model::safe_filename(&draft.name),
            draft.name
        );
        #[cfg(unix)]
        assert!(draft.name.len() <= 255);
        click(&mut app, &ctx, "Add to queue");
        let jobs = app.store.list().unwrap();
        assert_eq!(jobs.len(), 1);
        let saved = jobs[0].hls.as_ref().unwrap();
        assert_eq!(app.selected.as_deref(), Some(jobs[0].id.as_str()));
        let output = frame(&mut app, &ctx, egui::vec2(860., 600.), vec![]);
        assert!(app.dialog.is_none());
        assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape,
            egui::epaint::Shape::Text(text) if text.galley.job.text == "Dismiss"
                || text.galley.job.text.contains("Added the reviewed video"))));
        assert_eq!(saved.version, 5);
        assert_eq!(saved.youtube.as_ref().unwrap().video_id, "YE7VzlLtp-4");
        assert_eq!(
            saved.playlist.audio.as_ref().unwrap().format,
            service::Format::PackedAac
        );
        app.duplicate_download(&ctx, &jobs[0]);
        let draft = app.hls.as_ref().unwrap();
        assert!(draft.preview.is_none());
        assert_eq!(draft.url, "https://www.youtube.com/watch?v=YE7VzlLtp-4");
    }

    #[test]
    fn youtube_states_fit_and_cancel_discards_stale_worker_results() {
        for dark in [true, false] {
            for mode in ["youtube-qualities", "youtube-preview", "youtube-error"] {
                let (_temp, mut app, ctx) = fixture();
                app.interface.appearance = if dark {
                    Appearance::Dark
                } else {
                    Appearance::Light
                };
                app.configure_appearance(&ctx);
                app.youtube_sample(mode);
                for size in [egui::vec2(860., 600.), egui::vec2(1280., 860.)] {
                    frame(&mut app, &ctx, size, vec![]);
                    let output = frame(&mut app, &ctx, size, vec![]);
                    for label in ["Download video", "Change link", "×"] {
                        assert_visible(&output, size, label);
                    }
                    let labels: &[&str] = match mode {
                        "youtube-preview" => &[
                            "Video quality",
                            "Audio track",
                            "File name",
                            "Queue",
                            "Save to",
                            "Advanced",
                            "Add to queue",
                        ],
                        "youtube-error" => &["Couldn’t load video", "Try again"],
                        _ => &["Video quality", "Load video qualities"],
                    };
                    for label in labels {
                        assert_visible(&output, size, label);
                    }
                }
                assert!(app.store.list().unwrap().is_empty());
                let (sender, result) = mpsc::channel();
                let token = CancellationToken::new();
                app.hls.as_mut().unwrap().task = Some(Task {
                    inspecting: false,
                    cancel: token.clone(),
                    result,
                    progress: mpsc::channel().1,
                    retry: None,
                });
                click(&mut app, &ctx, "Cancel reading");
                assert!(token.is_cancelled());
                assert!(sender.send(Err(anyhow::anyhow!("obsolete error"))).is_err());
                assert!(app.hls.as_ref().unwrap().error.as_deref() != Some("obsolete error"));
                click(&mut app, &ctx, "×");
                assert!(app.hls.is_none());
            }
        }
    }

    #[test]
    fn site_video_handoff_and_pasted_url_open_quality_selection_without_queuing_html() {
        for url in [
            "https://www.youtube.com/watch?v=YE7VzlLtp-4",
            "https://www.bilibili.com/video/BV1hCnw65EaE/",
            "https://www.tiktok.com/@jannanickofficial/video/7696495296011930887",
            "https://www.bilibili.com/bangumi/play/ep733316",
            "https://www.twitch.tv/videos/2902385151",
        ] {
            let (_temp, mut app, ctx) = fixture();
            let id = format!("video:{}", Uuid::new_v4());
            app.store
                .request_browser_video_review(
                    &id,
                    &download_engine::browser_video::Review {
                        tiktok_post_fallback: None,
                        tiktok_playing_post: None,
                        offered_file: None,
                        user_agent: None,
                        browser_relay: None,
                        single_connection: false,
                        public_only: false,
                        page_url: url.into(),
                        page_title: "Video page".into(),
                        items: vec![],
                        truncated: false,
                    },
                )
                .unwrap();
            app.poll_browser_video_requests(&ctx);
            app.wait_for_io();
            assert_eq!(app.dialog, Some(Dialog::Hls), "{url}");
            assert!(app.hls.as_ref().unwrap().start_on_poll);
            assert_eq!(app.hls.as_ref().unwrap().url, url);
            assert!(app.store.list().unwrap().is_empty());
            assert!(app.store.next_browser_video_review().unwrap().is_none());
            app.hls = None;
            app.dialog = None;
            app.url = url.into();
            app.open_add();
            app.add();
            app.wait_for_io();
            assert_eq!(app.dialog, Some(Dialog::Hls), "{url}");
            assert_eq!(app.hls.as_ref().unwrap().url, url);
            assert!(app.store.list().unwrap().is_empty());
            // The extension's link handoff opens the same quality choice.
            app.hls = None;
            app.dialog = None;
            app.store
                .request_hls_page_preview(&format!("hls:{}", Uuid::new_v4()), url, None)
                .unwrap();
            app.hls_request_check = Instant::now() - Duration::from_secs(2);
            app.poll_hls_requests(&ctx);
            app.wait_for_io();
            assert_eq!(app.dialog, Some(Dialog::Hls), "{url}");
            assert!(app.hls.as_ref().unwrap().start_on_poll);
            assert!(app.store.list().unwrap().is_empty());
            // No frame is run: the deferred worker must not perform a live request in this test.
        }
    }

    fn browser_file_review(page: &str, filename: &str) -> download_engine::browser_video::Review {
        use download_engine::browser_video::{Item, Kind, Review};
        Review {
            user_agent: None,
            tiktok_post_fallback: None,
            tiktok_playing_post: None,
            offered_file: None,
            browser_relay: None,
            single_connection: false,
            public_only: false,
            page_url: page.into(),
            page_title: "Episode".into(),
            truncated: false,
            items: vec![Item {
                fallback_urls: Vec::new(),
                url: format!("https://cdn.example.test/{filename}"),
                filename: filename.into(),
                label: "Video".into(),
                kind: Kind::File,
                size: Some(42),
            }],
        }
    }

    fn offline_stream(server: &PreviewServer) -> download_engine::browser_video::Item {
        download_engine::browser_video::Item {
            url: server.url("/direct.m3u8"),
            fallback_urls: vec![],
            filename: "fixture.ts".into(),
            label: "Test stream".into(),
            kind: download_engine::browser_video::Kind::Hls,
            size: None,
        }
    }

    #[test]
    fn mixed_review_saves_stream_first_and_only_confirms_checked_files_after_reopen() {
        let server = PreviewServer::new();
        let (_temp, mut app, ctx) = fixture();
        let now = jiff::Timestamp::now().as_second();
        app.store.set_queue_running(MAIN_QUEUE, false).unwrap();
        app.store
            .schedule_queue(MAIN_QUEUE, now + 3600, now)
            .unwrap();
        app.refresh_and_wait();
        let page = server.url("/watch");
        let mut review = browser_file_review(&page, "Keep.mp4");
        review
            .items
            .extend(browser_file_review(&page, "Skip.mp4").items);
        review.items.push(offline_stream(&server));
        submit_review(&mut app, &ctx, &review);
        click(&mut app, &ctx, "Keep.mp4");
        click(&mut app, &ctx, "Choose quality");
        finish_preview(&mut app);
        let size = egui::vec2(1024., 768.);
        frame(&mut app, &ctx, size, vec![]);
        let output = frame(&mut app, &ctx, size, vec![]);
        assert_visible(
            &output,
            size,
            "Add the stream first, then confirm the checked files.",
        );
        assert_visible(&output, size, "Main queue · paused");
        click(&mut app, &ctx, "Add to queue");
        assert_eq!(app.dialog, Some(Dialog::BrowserVideo));
        let reopened = Store::open(app.store.paths.clone()).unwrap();
        let jobs = reopened.list().unwrap();
        assert_eq!(jobs.len(), 1);
        assert!(jobs[0].hls.is_some());
        let pending = reopened.next_browser_video_review().unwrap().unwrap();
        assert!(pending.remaining_files);
        assert_eq!(pending.review.items.len(), 1);
        assert_eq!(pending.review.items[0].filename, "Keep.mp4");
        frame(&mut app, &ctx, size, vec![]);
        let output = frame(&mut app, &ctx, size, vec![]);
        assert_visible(&output, size, "Stream queued. Confirm the remaining files.");
        assert_visible(&output, size, "Queue paused · 42 B");
        click(&mut app, &ctx, "Add to queue");
        let jobs = reopened.list().unwrap();
        assert_eq!(jobs.len(), 2);
        assert!(jobs.iter().any(|j| j.name == "Keep.mp4"));
        assert!(reopened.next_browser_video_review().unwrap().is_none());
        // A plain MP4 queued alongside a stream has no need for a browser port.
        let release = download_engine::native::handle_request(
            &reopened,
            download_engine::native::Request::ReleasedVideoReviews {
                request_ids: vec![pending.id.clone()],
            },
        );
        assert_eq!(release.released_reviews, [pending.id]);
    }

    #[test]
    fn stream_receipt_failure_rolls_back_and_paused_job_holds_its_relay_after_restart() {
        use download_engine::native;
        let server = PreviewServer::new();
        let (_temp, mut app, ctx) = fixture();
        let queue = app.store.create_queue("Later").unwrap();
        app.store.set_queue_running(&queue.id, false).unwrap();
        app.queue_id = queue.id;
        app.refresh_and_wait();
        let mut review = browser_file_review(&server.url("/watch"), "unused.mp4");
        review.items = vec![offline_stream(&server)];
        review.browser_relay = Some(download_engine::browser_relay::Session {
            page: review.page_url.clone(),
            origins: vec![server.url("")],
            port: 42000,
            token: Uuid::new_v4(),
            expires: jiff::Timestamp::now().as_second() + 300,
        });
        submit_review(&mut app, &ctx, &review);
        finish_preview(&mut app);
        let reopened = Store::open(app.store.paths.clone()).unwrap();
        let id = reopened.next_browser_video_review().unwrap().unwrap().id;
        let released = || {
            let response = native::handle_request(
                &reopened,
                native::Request::ReleasedVideoReviews {
                    request_ids: vec![id.clone()],
                },
            );
            assert!(response.ok, "{}", response.message);
            response.released_reviews
        };
        assert!(released().is_empty());
        let conn = rusqlite::Connection::open(app.store.paths.data.join("queue.sqlite3")).unwrap();
        conn.execute_batch(
            "CREATE TRIGGER fail_retire BEFORE UPDATE OF transfer_job ON browser_video_reviews
            BEGIN SELECT RAISE(ABORT,'simulated receipt failure'); END;",
        )
        .unwrap();
        app.add_hls();
        app.wait_for_io();
        let error = app.hls.as_ref().unwrap().error.as_deref().unwrap();
        assert!(error.contains("simulated receipt failure"), "{error}");
        assert!(reopened.list().unwrap().is_empty());
        assert_eq!(
            reopened.next_browser_video_review().unwrap().unwrap().id,
            id
        );
        conn.execute_batch("DROP TRIGGER fail_retire").unwrap();
        let draft = app.hls.as_ref().unwrap();
        let inspection = draft.inspection.clone().unwrap();
        let playlist = draft.preview.clone().unwrap();
        let receipt = draft.receipt.clone();
        app.add_hls();
        app.wait_for_io();
        let after = Store::open(app.store.paths.clone()).unwrap();
        assert!(after.next_browser_video_review().unwrap().is_none());
        let retry = |request: &str| {
            after.enqueue_video_preview(
                service::VideoPreview::Stream(&inspection, &playlist),
                "fixture.ts",
                None,
                &app.queue_id,
                request,
                Some(download_engine::browser_video::ReviewChoice::Stream {
                    id: id.clone(),
                    index: 0,
                    files: vec![],
                }),
            )
        };
        let (original, remaining) = retry(&receipt).unwrap();
        assert!(remaining.is_none());
        assert!(retry(&Uuid::new_v4().to_string()).is_err());
        let mut jobs = after.list().unwrap();
        assert_eq!(jobs.len(), 1);
        let mut job = jobs.pop().unwrap();
        assert_eq!(job.id, original.id);
        assert_eq!(
            job.hls.as_ref().unwrap().browser_relay,
            review.browser_relay
        );
        for status in [
            Status::Queued,
            Status::Downloading,
            Status::Paused,
            Status::Failed,
        ] {
            job.status = status;
            after.save(&job).unwrap();
            assert!(released().is_empty());
        }
        job.status = Status::Complete;
        job.total = Some(42);
        job.downloaded = 42;
        job.saved_path = Some(job.directory.join(&job.name));
        after.save(&job).unwrap();
        assert_eq!(released(), std::slice::from_ref(&id));
        after.remove(&job.id).unwrap();
        assert_eq!(released(), std::slice::from_ref(&id));
    }

    fn submit_review(
        app: &mut Desktop,
        ctx: &egui::Context,
        review: &download_engine::browser_video::Review,
    ) {
        app.store
            .request_browser_video_review(&format!("video:{}", Uuid::new_v4()), review)
            .unwrap();
        app.poll_browser_video_requests(ctx);
        app.wait_for_io();
    }

    /// A site page's review whose browser findings back up the site reader.
    fn site_review(app: &mut Desktop, ctx: &egui::Context, page: &str) {
        submit_review(app, ctx, &browser_file_review(page, "episode.mp4"));
        assert_eq!(app.dialog, Some(Dialog::Hls));
        let draft = app.hls.as_mut().unwrap();
        assert!(draft.fallback.is_some() && draft.start_on_poll);
        // No live lookup in tests: results are injected below.
        draft.start_on_poll = false;
    }
    fn reply(app: &mut Desktop, inspecting: bool, result: anyhow::Result<Loaded>) {
        let (sender, receiver) = mpsc::channel();
        app.hls.as_mut().unwrap().task = Some(Task {
            inspecting,
            cancel: CancellationToken::new(),
            result: receiver,
            progress: mpsc::channel().1,
            retry: None,
        });
        sender.send(result).unwrap();
    }

    #[test]
    fn tiktok_playing_file_is_offered_only_after_lookup_failure() {
        const POST: &str = "https://www.tiktok.com/@selected/video/22";
        for succeeds in [true, false] {
            let (_temp, mut app, ctx) = fixture();
            let now = jiff::Timestamp::now().as_second();
            app.store
                .schedule_queue(MAIN_QUEUE, now + 3600, now)
                .unwrap();
            app.hls_sample(true);
            let mut sample = app.hls.take().unwrap();
            let mut inspection = sample.inspection.take().unwrap();
            inspection.playlist = sample.preview.take();
            app.dialog = None;
            let mut review = browser_file_review(
                "https://www.tiktok.com/@previous/video/11?modal_id=22",
                "TikTok 22.mp4",
            );
            review.items[0].url = "https://v16.tiktok.com/this-clip".into();
            review.single_connection = true;
            review.browser_relay = Some(download_engine::browser_relay::Session {
                page: review.page_url.clone(),
                origins: vec!["https://v16.tiktok.com".into()],
                port: 42000,
                token: Uuid::new_v4(),
                expires: now + 120,
            });
            review.tiktok_playing_post = Some(POST.into());
            submit_review(&mut app, &ctx, &review);
            let draft = app.hls.as_mut().unwrap();
            assert_eq!(draft.url, POST);
            assert!(draft.start_on_poll && draft.fallback.is_some());
            draft.start_on_poll = false;
            if succeeds {
                reply(
                    &mut app,
                    true,
                    Ok(Loaded::Inspection(inspection, Some("Selected post".into()))),
                );
                frame(&mut app, &ctx, egui::vec2(1280., 860.), vec![]);
                assert!(app.hls.as_ref().unwrap().preview.is_some());
                click(&mut app, &ctx, "×");
                assert!(app.store.list().unwrap().is_empty());
            } else {
                reply(
                    &mut app,
                    true,
                    Err(anyhow::anyhow!("Qualities unavailable")),
                );
                app.hls_dialog(&ctx, Palette::for_context(&ctx));
                assert_eq!(app.dialog, Some(Dialog::BrowserVideo));
                let shown = frame(&mut app, &ctx, egui::vec2(1280., 860.), vec![]);
                text_rect(&shown, "TikTok 22.mp4");
                text_rect(&shown, "Use my browser session for this download");
                assert!(!shown.shapes.iter().any(|shape| matches!(&shape.shape,
                    egui::Shape::Text(text) if text.galley.job.text.contains("Qualities unavailable"))));
                assert!(app.store.list().unwrap().is_empty());
                // Override the default for this review. A redraw must not reset it.
                click(&mut app, &ctx, "Use my browser session for this download");
                click(&mut app, &ctx, "Add to queue");
                assert!(app.store.list().unwrap().is_empty());
                click(&mut app, &ctx, "Use my browser session for this download");
                click(&mut app, &ctx, "Add to queue");
                let jobs = app.store.list().unwrap();
                assert_eq!(jobs.len(), 1);
                assert_eq!(jobs[0].url, review.items[0].url);
            }
            app.wait_for_io();
            assert!(app.store.next_browser_video_review().unwrap().is_none());
        }
    }

    #[test]
    fn tab_download_waits_for_reader_failure_and_a_desktop_click() {
        const POST: &str = "https://www.tiktok.com/@selected/video/22";
        for (approve, queued) in [(false, false), (true, false), (true, true)] {
            let (_temp, mut app, ctx) = fixture();
            let now = jiff::Timestamp::now().as_second();
            app.store
                .schedule_queue(MAIN_QUEUE, now + 3600, now)
                .unwrap();
            let mut review = browser_file_review(
                "https://www.tiktok.com/@previous/video/11?modal_id=22",
                "video.mp4",
            );
            review.tiktok_post_fallback = Some(POST.into());
            review.items.clear();
            review.offered_file = Some(download_engine::browser_video::OfferedFile {
                url: "https://v16.tiktok.com/published-export".into(),
                filename: "TikTok 22.mp4".into(),
                post: Some(POST.into()),
                confirm_in_tab: false,
                session: download_engine::browser_relay::Session {
                    page: review.page_url.clone(),
                    origins: vec!["https://v16.tiktok.com".into()],
                    port: 42000,
                    token: Uuid::new_v4(),
                    expires: now + 120,
                },
            });
            submit_review(&mut app, &ctx, &review);
            let reader = app.hls.as_mut().unwrap();
            assert_eq!(reader.url, POST);
            assert!(reader.start_on_poll);
            reader.start_on_poll = false;
            if queued {
                let url = "https://v16.tiktok.com/selected-720p";
                reader.set_preview(Playlist {
                    public_only: false,
                    source: POST.into(),
                    url: url.into(),
                    quality: "720p".into(),
                    bandwidth: None,
                    duration_ms: 1000,
                    sequence: 0,
                    format: service::Format::Progressive,
                    parts: vec![service::Part {
                        url: url.into(),
                        range: Some(service::Range {
                            start: 0,
                            length: 100,
                        }),
                        initialization: false,
                    }],
                    audio: None,
                    dash: None,
                });
                reader.tiktok_selection = Some(download_engine::tiktok::Selection {
                    video_id: "22".into(),
                    author: "selected".into(),
                    gear: "720p".into(),
                    size: 100,
                    hash: "clip-720".into(),
                });
                click(&mut app, &ctx, "Add to queue");
                app.wait_for_io();
                let mut original = app.store.list().unwrap().pop().expect("queued quality");
                assert!(app.store.next_browser_video_review().unwrap().is_none());
                original.hls.as_mut().unwrap().tiktok_refresh_challenged = true;
                original.status = Status::Failed;
                app.store.save(&original).unwrap();
                app.browser_video_request_check = Instant::now() - Duration::from_secs(2);
                app.poll_browser_video_requests(&ctx);
                app.wait_for_io();
                assert_eq!(app.dialog, Some(Dialog::BrowserVideo));
                assert!(app.hls.is_none());
            } else {
                reply(
                    &mut app,
                    true,
                    Err(anyhow::anyhow!("Quality lookup unavailable")),
                );
                app.hls_dialog(&ctx, Palette::for_context(&ctx));
            }
            let size = egui::vec2(1280., 860.);
            frame(&mut app, &ctx, size, vec![]);
            let shown = frame(&mut app, &ctx, size, vec![]);
            assert_eq!(app.dialog, Some(Dialog::BrowserVideo), "queued={queued}");
            text_rect(&shown, "TikTok 22.mp4");
            text_rect(&shown, "Download video");
            text_rect(&shown, "Use my browser session for this download");
            assert!(!shown.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t)
                if t.galley.job.text.contains("Quality lookup unavailable") || t.galley.job.text.contains("Right-click"))));
            assert_eq!(app.store.list().unwrap().len(), usize::from(queued));
            if !approve {
                click(&mut app, &ctx, "Use my browser session for this download");
                click(&mut app, &ctx, "Add to queue");
                assert_eq!(app.store.list().unwrap().len(), usize::from(queued));
            }
            click(&mut app, &ctx, if approve { "Add to queue" } else { "×" });
            app.wait_for_io();
            let jobs = app.store.list().unwrap();
            assert_eq!(jobs.len(), usize::from(queued) + usize::from(approve));
            if approve {
                let saved = jobs.iter().find(|job| job.tab_file.is_some()).unwrap();
                assert_eq!(saved.url, review.offered_file.unwrap().url);
            }
        }
    }

    #[test]
    fn new_blue_button_click_replaces_only_its_own_failed_tiktok_preview() {
        const POST: &str = "https://www.tiktok.com/@selected/video/22";
        const OTHER: &str = "https://www.tiktok.com/@other/video/33";
        let size = egui::vec2(1280., 860.);
        for (previous, next) in [
            (POST, POST),
            (POST, OTHER),
            ("https://www.tiktok.com/@/video/22", POST),
        ] {
            let (_temp, mut app, ctx) = fixture();
            let mut first = browser_file_review(&format!("{previous}?lang=en"), "video.mp4");
            if previous != POST {
                first.page_url = "https://www.tiktok.com/@profile?modal_id=22".into();
                first.items.clear();
            }
            first.tiktok_post_fallback = Some(previous.into());
            submit_review(&mut app, &ctx, &first);
            app.hls.as_mut().unwrap().start_on_poll = false;
            reply(&mut app, true, Err(anyhow::anyhow!("TikTok browser check")));
            frame(&mut app, &ctx, size, vec![]);
            app.wait_for_io();
            let rendered = frame(&mut app, &ctx, size, vec![]);
            text_rect(&rendered, "Open this post in your browser");
            assert_eq!(
                app.hls.as_ref().unwrap().failed_browser_post(),
                Some(previous)
            );
            let mut later = browser_file_review(next, "video.mp4");
            later.tiktok_post_fallback = Some(next.into());
            app.browser_video_request_check = Instant::now() - Duration::from_secs(2);
            submit_review(&mut app, &ctx, &later);
            let current = app.hls.as_ref().unwrap();
            if next == POST {
                assert_eq!(current.url, POST);
                assert!(current.start_on_poll && current.error.is_none());
            } else {
                assert_eq!(current.failed_browser_post(), Some(POST));
                app.close_hls();
                app.poll_browser_video_requests(&ctx);
                assert_eq!(app.hls.as_ref().unwrap().url, OTHER);
            }
            assert!(app.store.list().unwrap().is_empty());
        }
    }

    #[test]
    fn tiktok_button_reads_the_same_post_only_once_for_generic_files() {
        const POST: &str = "https://www.tiktok.com/@creator/video/12345";
        let page = format!("{POST}?from=profile");
        let size = egui::vec2(1280., 860.);
        for succeeds in [true, false] {
            let (_temp, mut app, ctx) = fixture();
            // A completed inspection with local sample qualities; no live site requests.
            app.hls_sample(true);
            let mut sample = app.hls.take().unwrap();
            let mut inspection = sample.inspection.take().unwrap();
            inspection.playlist = sample.preview.take();
            app.dialog = None;
            let mut review = browser_file_review(&page, "video.mp4");
            review.tiktok_post_fallback = Some(POST.into());
            submit_review(&mut app, &ctx, &review);
            assert!(app.store.next_browser_video_review().unwrap().is_some());
            let first = app.hls.as_mut().unwrap();
            assert_eq!(first.url, page);
            assert!(first.start_on_poll);
            first.start_on_poll = false;
            if succeeds {
                reply(
                    &mut app,
                    true,
                    Ok(Loaded::Inspection(inspection, Some("Reviewed clip".into()))),
                );
                frame(&mut app, &ctx, size, vec![]);
                let first = app.hls.as_ref().unwrap();
                assert_eq!(first.title.as_deref(), Some("Reviewed clip"));
                assert!(first.preview.is_some());
                click(&mut app, &ctx, "×");
                assert!(app.hls.is_none());
            } else {
                reply(&mut app, true, Err(anyhow::anyhow!("TikTok browser check")));
                frame(&mut app, &ctx, size, vec![]);
                let draft = app.hls.as_ref().unwrap();
                assert_eq!(draft.error.as_deref(), Some("TikTok browser check"));
                assert!(!draft.start_on_poll && draft.task.is_none() && draft.preview.is_none());
                text_rect(&frame(&mut app, &ctx, size, vec![]), "TikTok browser check");
            }
            app.wait_for_io();
            assert!(app.store.next_browser_video_review().unwrap().is_none());
            assert!(app.store.list().unwrap().is_empty());
        }
    }

    #[test]
    fn tiktok_lookup_failure_keeps_the_named_choice_with_its_original_receipt() {
        const MODAL: &str = "https://www.tiktok.com/@profile?modal_id=67890";
        const POST: &str = "https://www.tiktok.com/@selected/video/67890";
        for (page, close_retry) in [(MODAL, false), (MODAL, true), (POST, false)] {
            let (_temp, mut app, ctx) = fixture();
            let now = jiff::Timestamp::now().as_second();
            app.store
                .schedule_queue(MAIN_QUEUE, now + 3600, now)
                .unwrap();
            let mut review = browser_file_review(page, "VIDEO.MP4");
            review.tiktok_post_fallback = Some(POST.into());
            review
                .items
                .extend(browser_file_review(page, "interview.mp4").items);
            submit_review(&mut app, &ctx, &review);
            let retry = app.hls.as_mut().unwrap();
            assert!(retry.start_on_poll && retry.fallback.is_some());
            retry.start_on_poll = false; // Inject the lookup result without contacting the site.
            if close_retry {
                click(&mut app, &ctx, "×");
                assert!(app.store.list().unwrap().is_empty());
            } else {
                reply(&mut app, true, Err(anyhow::anyhow!("Post unavailable")));
                app.hls_dialog(&ctx, Palette::for_context(&ctx));
                assert_eq!(app.dialog, Some(Dialog::BrowserVideo));
                assert!(app.hls.is_none());
                let rendered = frame(&mut app, &ctx, egui::vec2(1280., 860.), vec![]);
                assert!(!rendered.shapes.iter().any(|shape| matches!(&shape.shape,
                    egui::epaint::Shape::Text(text) if text.galley.job.text == "VIDEO.MP4")));
                assert!(app.store.list().unwrap().is_empty());
                click(&mut app, &ctx, "interview.mp4");
                click(&mut app, &ctx, "Add to queue");
                let jobs = app.store.list().unwrap();
                assert_eq!(jobs.len(), 1);
                assert_eq!(jobs[0].url, "https://cdn.example.test/interview.mp4");
            }
            app.wait_for_io();
            assert!(app.store.next_browser_video_review().unwrap().is_none());
        }
    }

    #[test]
    fn tiktok_modal_uses_only_the_clicked_post_and_preserves_other_media_reviews() {
        const POST: &str = "https://www.tiktok.com/@selected/video/67890";
        for (page, file, clicked, stream, use_post) in [
            (
                "https://www.tiktok.com/@profile?modal_id=67890",
                "video.mp4",
                true,
                false,
                true,
            ),
            (
                "https://www.tiktok.com/@previous/video/12345?modal_id=67890",
                "video.mp4",
                true,
                false,
                true,
            ),
            (
                "https://www.tiktok.com/@profile?modal_id=67890",
                "video.mp4",
                false,
                false,
                false,
            ),
            (
                "https://www.tiktok.com/@profile?modal_id=67890",
                "concert.mp4",
                true,
                false,
                false,
            ),
            (
                "https://www.tiktok.com/@profile?modal_id=67890",
                "video.mp4",
                true,
                true,
                false,
            ),
        ] {
            let (_temp, mut app, ctx) = fixture();
            let mut review = browser_file_review(page, file);
            review.tiktok_post_fallback = clicked.then(|| POST.into());
            if stream {
                let mut playlist = review.items[0].clone();
                playlist.kind = download_engine::browser_video::Kind::Hls;
                playlist.filename = "master.m3u8".into();
                playlist.url = "https://cdn.example.test/master.m3u8".into();
                review.items.push(playlist);
            }
            submit_review(&mut app, &ctx, &review);
            if use_post {
                let draft = app.hls.as_ref().unwrap();
                assert_eq!(draft.url, POST);
                assert!(draft.start_on_poll && draft.fallback.is_some());
            } else {
                assert_eq!(app.dialog, Some(Dialog::BrowserVideo));
                assert!(app.hls.is_none());
            }
            assert!(app.store.list().unwrap().is_empty());
        }
    }

    #[test]
    fn your_site_reader_opens_its_pages_and_its_list_replaces_the_browser_findings() {
        use download_engine::script_automation::{Language, READER_EXAMPLE, Script, Trigger};
        let page = "https://www.example.com/watch/a1";
        let (_temp, mut app, ctx) = fixture();
        app.store
            .save_script(&Script {
                id: Uuid::new_v4().to_string(),
                revision: 0,
                name: "Example reader".into(),
                language: Language::Lua,
                body: READER_EXAMPLE.into(),
                enabled: true,
                trigger: Trigger::SiteReader {
                    pages: vec!["www.example.com/watch/*".into()],
                },
                timeout_seconds: 60,
                change_files: false,
                extension: None,
            })
            .unwrap();
        // A page the reader covers opens like a built-in site, browser findings kept.
        site_review(&mut app, &ctx, page);
        let browser = app.store.next_browser_video_review().unwrap().unwrap().id;
        let found = download_engine::script_automation::Reading::from_value(serde_json::json!({
            "title": "Nature documentary",
            "items": [
                {"kind": "hls", "url": "https://cdn.example.com/a1/master.m3u8", "label": "All qualities"},
                {"kind": "file", "url": "https://cdn.example.com/a1/720.mp4", "label": "MP4 720p"},
            ],
        }))
        .unwrap();
        reply(
            &mut app,
            true,
            Ok(Loaded::Found(found.review(page).unwrap())),
        );
        frame(&mut app, &ctx, egui::vec2(1280., 860.), vec![]);
        assert!(app.hls.is_none());
        assert_eq!(app.dialog, Some(Dialog::BrowserVideo));
        let pending = app.store.next_browser_video_review().unwrap().unwrap();
        assert_ne!(
            pending.id, browser,
            "the browser's own findings were dismissed"
        );
        assert_eq!(pending.review.page_title, "Nature documentary");
        assert_eq!(pending.review.items.len(), 2);
        let output = frame(&mut app, &ctx, egui::vec2(1280., 860.), vec![]);
        text_rect(&output, "720.mp4");
        // The same page with the reader turned off is an ordinary page again.
        let mut reader = app.store.scripts().unwrap().remove(0);
        reader.enabled = false;
        app.store.save_script(&reader).unwrap();
        assert!(app.store.site_reader_for(page).unwrap().is_none());
    }

    #[test]
    fn reader_security_video_list_keeps_public_only_when_choosing_a_stream() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let (_temp, mut app, ctx) = fixture();
        app.store
            .save_proxy_settings(
                &app.store.proxy_settings().unwrap(),
                download_engine::proxy::Settings {
                    mode: download_engine::proxy::Mode::Direct,
                    ..Default::default()
                },
                download_engine::proxy::LoginChange::Remove,
            )
            .unwrap();
        let found = download_engine::script_automation::Reading::from_value(serde_json::json!({
            "items": [
                {"kind": "hls", "url": format!("http://{}/master.m3u8", listener.local_addr().unwrap())},
                {"kind": "file", "url": "https://example.com/video.mp4"}
            ]
        })).unwrap();
        app.open_found_videos(
            found.review("https://example.com/watch").unwrap(),
            MAIN_QUEUE,
        );
        click(&mut app, &ctx, "Choose quality");
        finish_preview(&mut app);
        let draft = app.hls.as_ref().unwrap();
        assert!(draft.public_only);
        assert!(draft.error.as_ref().unwrap().contains("public internet"));
        assert!(draft.preview.is_none() && app.store.list().unwrap().is_empty());
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn failed_site_reader_falls_back_to_what_the_browser_found() {
        let page = "https://www.bilibili.com/bangumi/play/ep733316";
        let size = egui::vec2(1280., 860.);
        let (_temp, mut app, ctx) = fixture();
        site_review(&mut app, &ctx, page);
        // The browser's findings stay pending while the reader works.
        assert!(app.store.next_browser_video_review().unwrap().is_some());
        reply(
            &mut app,
            true,
            Err(anyhow::anyhow!(
                "This Bilibili video is not available in your region"
            )),
        );
        frame(&mut app, &ctx, size, vec![]);
        assert!(app.hls.is_none());
        assert_eq!(app.dialog, Some(Dialog::BrowserVideo));
        let output = frame(&mut app, &ctx, size, vec![]);
        text_rect(
            &output,
            "Showing the media your browser found because this page could not be read directly: This Bilibili video is not available in your region",
        );
        text_rect(&output, "episode.mp4");
        click(&mut app, &ctx, "Add to queue");
        let jobs = app.store.list().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].url, "https://cdn.example.test/episode.mp4");
        assert_eq!(jobs[0].source_page.as_deref(), Some(page));
        assert!(app.store.next_browser_video_review().unwrap().is_none());

        // A later quality error stays in the reader; closing it drops the findings.
        let (_temp, mut app, ctx) = fixture();
        site_review(&mut app, &ctx, page);
        reply(&mut app, false, Err(anyhow::anyhow!("quality failed")));
        frame(&mut app, &ctx, size, vec![]);
        assert_eq!(app.dialog, Some(Dialog::Hls));
        assert_eq!(
            app.hls.as_ref().unwrap().error.as_deref(),
            Some("quality failed")
        );
        click(&mut app, &ctx, "×");
        assert!(app.hls.is_none() && app.dialog.is_none());
        assert!(app.store.next_browser_video_review().unwrap().is_none());
        assert!(app.store.list().unwrap().is_empty());

        // A typed address is a manual entry: no findings, no Referer page.
        let (_temp, mut app, ctx) = fixture();
        site_review(&mut app, &ctx, page);
        click(&mut app, &ctx, page);
        frame(&mut app, &ctx, size, vec![egui::Event::Text("x".into())]);
        app.wait_for_io();
        assert!(app.hls.as_ref().unwrap().fallback.is_none());
        assert!(app.store.next_browser_video_review().unwrap().is_none());
        let stream = "https://cdn.example.test/master.m3u8";
        app.hls = None;
        app.dialog = None;
        app.open_page_stream(
            stream,
            Some("https://videos.example.test/watch"),
            &app.queue_id.clone(),
            None,
        );
        app.hls.as_mut().unwrap().start_on_poll = false;
        assert!(app.hls.as_ref().unwrap().page.is_some());
        click(&mut app, &ctx, stream);
        frame(&mut app, &ctx, size, vec![egui::Event::Text("x".into())]);
        assert!(app.hls.as_ref().unwrap().page.is_none());
    }

    #[test]
    fn hls_preview_actions_fit_both_themes_at_the_minimum_window_size() {
        for dark in [false, true] {
            let (_temp, mut app, ctx) = fixture();
            app.interface.appearance = if dark {
                Appearance::Dark
            } else {
                Appearance::Light
            };
            app.configure_appearance(&ctx);
            app.hls_sample(true);
            for size in [egui::vec2(860.0, 600.0), egui::vec2(1280.0, 860.0)] {
                frame(&mut app, &ctx, size, vec![]);
                let output = frame(&mut app, &ctx, size, vec![]);
                for label in [
                    "Download video",
                    "Change link",
                    "File name",
                    "Queue",
                    "Save to",
                    "Add to queue",
                    "×",
                ] {
                    assert_visible(&output, size, label);
                }
            }
            assert!(app.store.list().unwrap().is_empty());
        }
    }
    #[test]
    fn choosing_another_quality_invalidates_preview_and_queueing_requires_review() {
        let server = PreviewServer::new();
        let (_temp, mut app, ctx) = fixture();
        let now = jiff::Timestamp::now().as_second();
        app.store
            .schedule_queue(MAIN_QUEUE, now + 3600, now)
            .unwrap();
        app.refresh_and_wait();
        app.open_browser_stream(&server.url("/master.m3u8"), MAIN_QUEUE, None);
        finish_preview(&mut app);
        let draft = app.hls.as_ref().unwrap();
        assert!(draft.preview.is_some(), "{:?}", draft.error);
        let labels = draft
            .inspection
            .as_ref()
            .unwrap()
            .variants
            .iter()
            .map(|v| v.label())
            .collect::<Vec<_>>();
        click(&mut app, &ctx, "360p");
        let old = app
            .hls
            .as_ref()
            .unwrap()
            .task
            .as_ref()
            .unwrap()
            .cancel
            .clone();
        assert!(app.hls.as_ref().unwrap().preview.is_none());
        assert_cannot_queue(&mut app, &ctx);
        assert!(app.store.list().unwrap().is_empty());
        click(&mut app, &ctx, "720p");
        assert!(old.is_cancelled());
        finish_preview(&mut app);
        assert_eq!(
            app.hls.as_ref().unwrap().preview.as_ref().unwrap().quality,
            labels[1]
        );
        assert!(app.store.list().unwrap().is_empty());
        click(&mut app, &ctx, "Add to queue");
        assert_eq!(app.dialog, None);
        let jobs = app.store.list().unwrap();
        assert_eq!(jobs.len(), 1);
        assert!(jobs[0].hls.is_some());
        assert_eq!(jobs[0].status, Status::Queued);
        app.duplicate_download(&ctx, &jobs[0]);
        assert_eq!(app.dialog, Some(Dialog::Hls));
        assert!(app.hls.as_ref().unwrap().preview.is_none());
        assert_eq!(app.store.list().unwrap().len(), 1);
    }
    #[test]
    fn browser_preview_waits_for_existing_dialog_and_never_adds_a_job() {
        let (_temp, mut app, ctx) = fixture();
        let id = format!("hls:{}", Uuid::new_v4());
        app.store
            .request_hls_page_preview(&id, "https://example.com/master.m3u8", None)
            .unwrap();
        app.dialog = Some(Dialog::Add);
        app.url = "https://example.com/unsaved.zip".into();
        app.poll_hls_requests(&ctx);
        app.wait_for_io();
        assert_eq!(app.dialog, Some(Dialog::Add));
        assert!(app.store.next_hls_preview().unwrap().is_some());
        app.dialog = None;
        app.poll_hls_requests(&ctx);
        app.wait_for_io();
        assert_eq!(app.dialog, Some(Dialog::Hls));
        assert!(app.hls.as_ref().unwrap().preview.is_none());
        assert!(app.store.list().unwrap().is_empty());
        assert!(app.store.next_hls_preview().unwrap().is_none());
    }
    #[test]
    fn audio_selection_clears_review_and_new_quality_restores_its_default() {
        let server = PreviewServer::new();
        let (temp, mut app, ctx) = fixture();
        let now = jiff::Timestamp::now().as_second();
        app.store
            .schedule_queue(MAIN_QUEUE, now + 3600, now)
            .unwrap();
        app.refresh_and_wait();
        let folder = temp.path().join("chosen-videos");
        app.open_browser_stream(&server.url("/master.m3u8"), MAIN_QUEUE, folder.to_str());
        finish_preview(&mut app);
        assert!(app.hls.as_ref().unwrap().preview.is_some());
        app.hls.as_mut().unwrap().name = "My video.mp4".into();
        click(&mut app, &ctx, "English · en");
        click(&mut app, &ctx, "Spanish · es");
        assert_eq!(app.hls.as_ref().unwrap().audio_selected, 1);
        assert!(app.hls.as_ref().unwrap().preview.is_none());
        assert!(app.hls.as_ref().unwrap().task.is_some());
        finish_preview(&mut app);
        assert_eq!(
            app.hls
                .as_ref()
                .unwrap()
                .preview
                .as_ref()
                .unwrap()
                .audio
                .as_ref()
                .unwrap()
                .language
                .as_deref(),
            Some("es")
        );
        assert!(app.store.list().unwrap().is_empty());
        let labels: Vec<_> = app
            .hls
            .as_ref()
            .unwrap()
            .inspection
            .as_ref()
            .unwrap()
            .variants
            .iter()
            .map(|v| v.label())
            .collect();
        click(&mut app, &ctx, "720p");
        assert_eq!(app.hls.as_ref().unwrap().audio_selected, 0);
        assert!(app.hls.as_ref().unwrap().preview.is_none());
        finish_preview(&mut app);
        let draft = app.hls.as_ref().unwrap();
        let reviewed = draft.preview.clone().unwrap();
        assert_eq!(reviewed.quality, labels[1]);
        assert_eq!(
            reviewed.audio.as_ref().unwrap().language.as_deref(),
            Some("en")
        );
        assert_eq!(draft.name, "My video.mp4");
        assert_eq!(draft.folder, folder.to_str().unwrap());
        assert!(app.store.list().unwrap().is_empty());
        click(&mut app, &ctx, "Add to queue");
        let jobs = app.store.list().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].hls.as_ref().unwrap().playlist, reviewed);
        assert!(jobs[0].name.ends_with(".mp4"));
    }
    #[test]
    fn audio_picker_and_preview_fit_small_windows_in_both_themes() {
        for dark in [false, true] {
            for preview in [false, true] {
                let (_temp, mut app, ctx) = fixture();
                app.interface.appearance = if dark {
                    Appearance::Dark
                } else {
                    Appearance::Light
                };
                app.configure_appearance(&ctx);
                app.hls_audio_sample(preview);
                let size = egui::vec2(860.0, 600.0);
                frame(&mut app, &ctx, size, vec![]);
                let output = frame(&mut app, &ctx, size, vec![]);
                let labels = if preview {
                    vec![
                        "English · en",
                        "Change link",
                        "File name",
                        "Queue",
                        "Save to",
                        "Advanced",
                        "Add to queue",
                    ]
                } else {
                    vec![
                        "Video quality",
                        "Audio track",
                        "English · en",
                        "Load video qualities",
                    ]
                };
                for label in labels.into_iter().chain(["×"]) {
                    assert_visible(&output, size, label);
                }
                assert!(app.store.list().unwrap().is_empty());
            }
        }
    }
    #[test]
    fn dash_review_retains_selected_audio_and_requires_explicit_queue_add() {
        let (_temp, mut app, ctx) = fixture();
        let now = jiff::Timestamp::now().as_second();
        app.store
            .schedule_queue(MAIN_QUEUE, now + 3600, now)
            .unwrap();
        app.refresh_and_wait();
        app.dash_sample(true);
        let reviewed = app.hls.as_ref().unwrap().preview.clone().unwrap();
        frame(&mut app, &ctx, egui::vec2(860., 600.), vec![]);
        assert!(app.store.list().unwrap().is_empty());
        click(&mut app, &ctx, "Add to queue");
        let jobs = app.store.list().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].hls.as_ref().unwrap().playlist, reviewed);
        assert_eq!(jobs[0].hls.as_ref().unwrap().version, 3);
        assert_eq!(jobs[0].status, Status::Queued);
        app.duplicate_download(&ctx, &jobs[0]);
        assert!(app.hls.as_ref().unwrap().preview.is_none());
        assert!(app.hls.as_ref().unwrap().url.ends_with("main.mpd"));
    }
}
