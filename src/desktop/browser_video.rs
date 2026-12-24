use super::*;
use download_engine::{
    browser_batch::{Destination, Options},
    browser_video::{Kind, Pending, Review},
};

#[derive(Default)]
pub(super) struct Requests {
    reading: Option<background_io::Task<Option<(State, bool)>>>,
    ready: Option<(State, bool)>,
    dismissals: HashMap<String, background_io::Task<()>>,
}

pub(super) struct State {
    pending: Pending,
    selected: Vec<bool>,
    named_files_only: bool,
    use_tab: bool,
    search: String,
    queue: String,
    destination: usize,
    options: Options,
    error: Option<String>,
    saving: Option<background_io::Task<Vec<String>>>,
}

impl State {
    pub(super) fn review_id(&self) -> &str {
        &self.pending.id
    }
    pub(super) fn checked_files(&self) -> Vec<usize> {
        self.selected
            .iter()
            .enumerate()
            .filter_map(|(index, checked)| checked.then_some(index))
            .collect()
    }
    pub(super) fn has_checked_files(&self) -> bool {
        self.selected.contains(&true)
    }
    pub(super) fn show_remaining_files(&mut self, review: Review) {
        self.selected = vec![true; review.items.len()];
        self.pending.review = review;
        self.pending.remaining_files = true;
        self.use_tab = false;
        self.error = None;
        self.named_files_only = false;
        self.search.clear();
    }
    pub(super) fn clicked_post(&self) -> Option<&str> {
        let review = &self.pending.review;
        review
            .tiktok_post_fallback
            .as_deref()
            .or_else(|| tiktok_tab_post(review))
    }

    fn has_named_file(&self) -> bool {
        self.pending
            .review
            .items
            .iter()
            .any(|item| !item.is_generic_video_file())
    }

    pub(super) fn offer_after_reader_failure(&mut self, attempted_url: &str) -> bool {
        // A review stays attached only to its original page or the validated
        // clicked post. The built-in TikTok reader fetched that post already.
        if self.pending.review.generic_file_list_post().is_some()
            && download_engine::tiktok::is_url(attempted_url)
        {
            self.named_files_only = true;
        }
        self.pending.review.offered_file.is_some()
            || !self.named_files_only
            || self.has_named_file()
    }

    /// The one stream of a list that offers nothing else to choose or read.
    pub(super) fn only_stream(&self) -> Option<usize> {
        let review = &self.pending.review;
        (self.error.is_none()
            && review.offered_file.is_none()
            && !review.truncated
            && matches!(review.items.as_slice(), [item] if item.kind != Kind::File))
        .then_some(0)
    }

    #[cfg(test)]
    pub(super) fn saving(&self) -> bool {
        self.saving.is_some()
    }
    fn new(pending: Pending, queue: &str, options: Options) -> Self {
        let queue = options
            .queues
            .iter()
            .find(|q| q.id == queue)
            .or(options.queues.first())
            .map(|q| q.id.clone())
            .unwrap_or_default();
        Self {
            selected: vec![pending.remaining_files; pending.review.items.len()],
            pending,
            named_files_only: false,
            use_tab: false,
            search: String::new(),
            queue,
            destination: 0,
            options,
            error: None,
            saving: None,
        }
    }
    fn destination(&self) -> Destination {
        self.options
            .destinations
            .get(self.destination)
            .map_or(Destination::Automatic, |v| v.id)
    }
}

// Only validated tab files identify a post here. A permalink alone can
// trigger the site reader, but must never preselect session access.
fn tiktok_tab_post(review: &Review) -> Option<&str> {
    review
        .tiktok_playing_post
        .as_deref()
        .or_else(|| review.offered_file.as_ref()?.post.as_deref())
}

fn file_list(
    ui: &mut egui::Ui,
    p: Palette,
    review: &Review,
    selected: &mut [bool],
    search: &mut String,
    named_only: bool,
) -> Option<usize> {
    let mut preview = None;
    ui.horizontal(|ui| {
        ui.strong(if review.single_connection {
            tr("Generated downloads")
        } else {
            tr("Select videos")
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                view::line_edit(search)
                    .hint_text(tr("Search videos…"))
                    .desired_width(ui.available_width().min(230.))
                    .char_limit(200),
            );
        });
    });
    let needle = search.trim().to_lowercase();
    // Filtering never renumbers the review receipt.
    let visible = review.items.iter().enumerate().filter(|(_, item)| {
        (!named_only || !item.is_generic_video_file())
            && (needle.is_empty()
                || [&item.filename, &item.label, &item.url]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&needle)))
    });
    let lead = ui
        .painter()
        .layout_no_wrap(
            "DASH".into(),
            egui::TextStyle::Body.resolve(ui.style()),
            p.accent,
        )
        .size()
        .x
        .max(ui.spacing().icon_width);
    super::video_dialog::field_frame(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        egui::ScrollArea::vertical()
            .id_salt("browser-video-list")
            .max_height(185.0)
            .show(ui, |ui| {
                let mut seen = false;
                for (index, item) in visible {
                    if seen {
                        ui.separator();
                    }
                    seen = true;
                    ui.push_id(index, |ui| {
                        ui.horizontal(|ui| {
                            let file = item.kind == Kind::File;
                            let selection = ui
                                .horizontal(|ui| {
                                    ui.set_width(lead);
                                    if file {
                                        Some(ui.square_checkbox(&mut selected[index], ""))
                                    } else {
                                        ui.label(
                                            RichText::new(if item.kind == Kind::Hls {
                                                "HLS"
                                            } else {
                                                "DASH"
                                            })
                                            .color(p.accent),
                                        );
                                        None
                                    }
                                })
                                .inner;
                            let right = if file {
                                item.size
                                    .map(bytes)
                                    .unwrap_or_else(|| tr("Size unknown").into())
                            } else {
                                tr("Choose quality").to_owned()
                            };
                            let reserve = (view::button_width(ui, &right) + 12.)
                                .min(ui.available_width() * 0.55);
                            let label = ui
                                .vertical(|ui| {
                                    ui.set_width((ui.available_width() - reserve).max(40.));
                                    let name = ui
                                        .add(
                                            egui::Label::new(
                                                RichText::new(&item.filename).strong(),
                                            )
                                            .truncate()
                                            .sense(egui::Sense::click()),
                                        )
                                        .on_hover_text(&item.url);
                                    if !item.label.is_empty() && item.label != item.filename {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&item.label).small().color(p.muted),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(&item.label);
                                    }
                                    name
                                })
                                .inner;
                            if let Some(selection) = selection {
                                selection.labelled_by(label.id);
                                if label.clicked() {
                                    selected[index] = !selected[index];
                                }
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if file {
                                        ui.add(egui::Label::new(right).truncate());
                                    } else if ui.add(egui::Button::new(right).truncate()).clicked()
                                        || label.clicked()
                                    {
                                        preview = Some(index);
                                    }
                                },
                            );
                        });
                    });
                }
                if !seen {
                    ui.label(tr("No videos match your search."));
                }
            });
    });
    if review.truncated {
        ui.colored_label(
            p.warning,
            tr("This page has more media than can be shown in one review."),
        );
    }
    preview
}

impl Desktop {
    #[cfg(test)]
    pub(super) fn browser_requests_pending(&self) -> bool {
        self.browser_video_requests.reading.is_some()
            || !self.browser_video_requests.dismissals.is_empty()
    }
    pub(super) fn poll_browser_video_requests(&mut self, ctx: &egui::Context) {
        self.browser_video_requests
            .dismissals
            .retain(|_, task| match task.poll() {
                Some(result) => {
                    if let Err(error) = result {
                        self.notice = Some(Notice::error(tf!(
                            "Cannot dismiss this video review: {error:#}",
                            error = error
                        )));
                    }
                    false
                }
                None => true,
            });
        if let Some(result) = self
            .browser_video_requests
            .reading
            .as_mut()
            .and_then(background_io::Task::poll)
        {
            self.browser_video_requests.reading = None;
            match result {
                Ok(incoming) => self.browser_video_requests.ready = incoming,
                Err(error) => {
                    self.notice = Some(Notice::error(tf!(
                        "Cannot open video review: {error:#}",
                        error = error
                    )))
                }
            }
        }
        if let Some(dialog) = self.dialog.as_ref() {
            let Some(failed_post) = self
                .hls
                .as_ref()
                .and_then(hls::State::failed_browser_post)
                .filter(|_| *dialog == Dialog::Hls)
            else {
                return;
            };
            if let Some((next, _)) = &self.browser_video_requests.ready {
                // A profile modal may supply only the numeric ID and a direct
                // tab supplies its author. Both canonical links name one post.
                if !next
                    .clicked_post()
                    .is_some_and(|post| post.rsplit('/').next() == failed_post.rsplit('/').next())
                {
                    return;
                }
                // A fresh click can replace its own failed lookup. Other dialogs,
                // edits and unrelated reviews wait for the user as usual.
                self.close_hls();
            }
        }
        if let Some((state, reader)) = self.browser_video_requests.ready.take() {
            let review = &state.pending.review;
            let page = tiktok_tab_post(review)
                .unwrap_or(&review.page_url)
                .to_owned();
            if reader {
                let queue = state.queue.clone();
                if state.pending.review.items.is_empty()
                    && state.pending.review.offered_file.is_none()
                    && state.clicked_post().is_none()
                {
                    self.discard_browser_video(state);
                    self.open_browser_stream(&page, &queue, None);
                } else {
                    self.open_site_video(state, &page, &queue);
                }
            } else {
                self.open_browser_findings(state, None);
            }
            self.show_window(ctx);
            return;
        }
        if self.browser_video_requests.reading.is_some()
            || !self.browser_video_requests.dismissals.is_empty()
            || self.browser_video_request_check.elapsed() < Duration::from_secs(1)
        {
            return;
        }
        self.browser_video_request_check = Instant::now();
        let store = self.store.clone();
        let queue = self.queue_id.clone();
        match background_io::Task::spawn(Some(ctx.clone()), move || {
            store
                .next_browser_video_review()?
                .map(|pending| {
                    let page = &pending.review.page_url;
                    let reader = pending.failed_transfer_queue.is_none()
                        && !pending.remaining_files
                        && !pending.review.is_single_tiktok_offer()
                        && (tiktok_tab_post(&pending.review).is_some()
                            || pending.review.page_reader_applies()
                                && (download_engine::hls::is_site_video(page)
                                    || store.site_reader_for(page)?.is_some()));
                    let queue = pending
                        .failed_transfer_queue
                        .clone()
                        .unwrap_or_else(|| queue.clone());
                    Ok((
                        State::new(pending, &queue, store.browser_batch_options()?),
                        reader,
                    ))
                })
                .transpose()
        }) {
            Ok(task) => self.browser_video_requests.reading = Some(task),
            Err(error) => self.notice = Some(Notice::error(error.to_string())),
        }
    }

    pub(super) fn open_browser_findings(&mut self, mut state: State, error: Option<&str>) {
        let review = &state.pending.review;
        state.use_tab = self.interface.tiktok_browser_session && tiktok_tab_post(review).is_some();
        if review.tiktok_playing_post.is_some() {
            state.selected.fill(true);
        }
        if review.offered_file.is_none()
            && !state.named_files_only
            && let Some(post) = review.generic_file_list_post()
        {
            let post = post.to_owned();
            state.named_files_only = true;
            let queue = state.queue.clone();
            self.open_site_video(state, &post, &queue);
            return;
        }
        state.error = error
            .filter(|_| review.offered_file.is_none() && review.tiktok_playing_post.is_none())
            .map(|error| tf!(
                "Showing the media your browser found because this page could not be read directly: {error}",
                error = error
            ));
        // A single stream leaves nothing to pick in the list, so its quality
        // picker opens at once. A message about the page keeps the list.
        let only_stream = state.only_stream();
        self.browser_video = Some(state);
        self.dialog = Some(Dialog::BrowserVideo);
        if let Some(index) = only_stream {
            self.choose_review_stream_quality(index);
        }
    }

    /// Hand one stream of the open review to the quality picker. If the review
    /// no longer holds it, the list stays open and shows why.
    fn choose_review_stream_quality(&mut self, index: usize) {
        let Some(draft) = &mut self.browser_video else {
            return;
        };
        let queue = draft.queue.clone();
        let folder = draft
            .options
            .destinations
            .get(draft.destination)
            .and_then(|d| d.path.clone());
        let page = draft.pending.review.page_url.clone();
        let public_only = draft.pending.review.public_only;
        let user_agent = draft.pending.review.user_agent.clone();
        let browser_relay = draft.pending.review.browser_relay.clone();
        // Even a lone stream must keep its browser connection until the user
        // closes the dialog or the queue transaction takes ownership of it.
        let item = self
            .store
            .preview_browser_video_stream(&draft.pending.id, index);
        match item {
            Ok(item) => {
                let review = self.browser_video.take();
                self.dialog = None;
                self.open_review_stream(
                    item,
                    download_engine::hls::BrowserContext {
                        page: Some(&page),
                        user_agent: user_agent.as_deref(),
                        relay: browser_relay.as_ref(),
                    },
                    &queue,
                    folder.as_deref(),
                    public_only,
                );
                if let Some(stream) = &mut self.hls {
                    stream.stream_review = review.map(|state| (state, index));
                }
            }
            Err(error) => draft.error = Some(error.to_string()),
        }
    }

    /// Drop a fallback review that the site reader made unnecessary.
    pub(super) fn discard_browser_video(&mut self, state: State) {
        let id = state.pending.id;
        if self.browser_video_requests.dismissals.contains_key(&id) {
            return;
        }
        let store = self.store.clone();
        let receipt = id.clone();
        match background_io::Task::spawn(self.background_io.context.clone(), move || {
            store.dismiss_browser_video_review(&receipt)
        }) {
            Ok(task) => {
                self.browser_video_requests.dismissals.insert(id, task);
            }
            Err(error) => self.notice = Some(Notice::error(error.to_string())),
        }
    }

    /// Show what a site reader found in the same list the browser's findings use.
    pub(super) fn open_found_videos(&mut self, review: Review, queue: &str) {
        let id = format!("video:{}", Uuid::new_v4());
        let result = self
            .store
            .request_browser_video_review(&id, &review)
            .and_then(|_| self.store.browser_batch_options());
        match result {
            Ok(options) => {
                self.browser_video = Some(State::new(
                    Pending {
                        id,
                        review,
                        remaining_files: false,
                        failed_transfer_queue: None,
                    },
                    queue,
                    options,
                ));
                self.dialog = Some(Dialog::BrowserVideo);
            }
            Err(error) => {
                self.notice = Some(Notice::error(tf!(
                    "Cannot open video review: {error:#}",
                    error = error
                )))
            }
        }
    }

    fn close_browser_video(&mut self) -> bool {
        if self
            .browser_video
            .as_ref()
            .is_some_and(|draft| draft.saving.is_some())
        {
            return false;
        }
        let Some(draft) = &mut self.browser_video else {
            return false;
        };
        if let Err(error) = self.store.dismiss_browser_video_review(&draft.pending.id) {
            draft.error = Some(tf!(
                "Cannot dismiss this video review: {error:#}",
                error = error
            ));
            return false;
        }
        self.browser_video = None;
        self.dialog = None;
        true
    }

    fn add_browser_video_files(&mut self, approve_file: bool) {
        let Some(draft) = &mut self.browser_video else {
            return;
        };
        let playing = draft.pending.review.tiktok_playing_post.is_some();
        if draft.saving.is_some() || ((approve_file || playing) && !draft.use_tab) {
            return;
        }
        let indices = draft.checked_files();
        let store = self.store.clone();
        let id = draft.pending.id.clone();
        let queue = draft.queue.clone();
        let destination = draft.destination();
        draft.error = None;
        match background_io::Task::spawn(self.background_io.context.clone(), move || {
            if approve_file {
                store.approve_tab_download(&id, &queue, destination)
            } else {
                store.add_browser_video_selection(&id, &indices, &queue, destination)
            }
        }) {
            Ok(task) => draft.saving = Some(task),
            Err(error) => draft.error = Some(error.to_string()),
        }
    }

    pub(super) fn poll_browser_video_save(&mut self) {
        let Some(draft) = &mut self.browser_video else {
            return;
        };
        let Some(result) = draft.saving.as_mut().and_then(background_io::Task::poll) else {
            return;
        };
        draft.saving = None;
        match result {
            Ok(ids) => {
                self.queue_id.clone_from(&draft.queue);
                if let [id] = ids.as_slice() {
                    self.expect_added_status(id);
                }
                self.set_selection(ids.first().cloned());
                self.view = View::Downloads;
                self.filter = Filter::All;
                self.search.clear();
                self.category = None;
                self.browser_video = None;
                self.dialog = None;
                self.notice = Some(Notice::success(tf!(
                    "Added {} selected video files.",
                    ids.len()
                )));
                self.force_refresh();
            }
            Err(error) => {
                draft.error = Some(tf!("Could not add video files: {error:#}", error = error))
            }
        }
    }

    pub(super) fn browser_video_dialog(&mut self, ctx: &egui::Context, p: Palette) {
        self.poll_browser_video_save();
        let Some(draft) = &mut self.browser_video else {
            self.dialog = None;
            return;
        };
        use super::video_dialog::{self as video, Action, Footer};
        let saving = draft.saving.is_some();
        let mut reload = false;
        let mut preview = None;
        let review = &draft.pending.review;
        let playing = review.tiktok_playing_post.is_some();
        let offer = review.offered_file.as_ref();
        let empty = review.items.is_empty() && offer.is_none();
        let show_list = !review.items.is_empty() && !offer.is_some_and(|file| file.post.is_some());
        let single = show_list
            && offer.is_none()
            && !review.truncated
            && !draft.named_files_only
            && matches!(review.items.as_slice(), [item] if item.kind==Kind::File);
        if single {
            draft.selected[0] = true;
        }
        let site = video::site(&review.page_url);
        let source = if review.page_title.is_empty() {
            site
        } else {
            format!("{site} · {}", review.page_title)
        };
        let action = video::show(ctx, p, &source, None, saving, |ui| {
            if draft.pending.remaining_files {
                ui.strong(tr("Stream queued. Confirm the remaining files."));
            }
            if empty {
                video::message(
                    ui,
                    p,
                    false,
                    tr("No supported video found"),
                    tr(
                        "The browser did not find a direct video file or an HLS / DASH playlist on this page.",
                    ),
                );
                ui.label(tr("Turn on Detect media while browsing in the browser extension, play the video, then try Find videos again."));
                if let Some(error) = &draft.error {
                    ui.colored_label(p.warning, error);
                }
                return Footer {
                    primary: None,
                    cancel: tr("Close"),
                    status: tr("Nothing has been downloaded.").into(),
                };
            }
            if let Some(file) = offer {
                if draft.pending.failed_transfer_queue.is_some() {
                    ui.colored_label(p.warning, tr("Download failed"));
                }
                video::filename(ui, p, &file.filename, None);
                ui.label(RichText::new(video::site(&file.url)).small().color(p.muted));
                if file.confirm_in_tab {
                    ui.label(tr("Right-click the playing video so Download Engine can confirm the site offers Download video."));
                }
            }
            if single {
                let file = &review.items[0];
                video::filename(ui, p, &file.filename, None);
                ui.label(RichText::new(video::site(&file.url)).small().color(p.muted));
            } else if show_list {
                ui.add_enabled_ui(!draft.use_tab, |ui| {
                    preview = file_list(
                        ui,
                        p,
                        review,
                        &mut draft.selected,
                        &mut draft.search,
                        draft.named_files_only,
                    );
                });
            }
            let count = draft.selected.iter().filter(|s| **s).count();
            let destinations = &draft.options.destinations;
            let starts = video::settings(
                ui,
                None::<fn(&mut egui::Ui)>,
                |ui| {
                    let selected = destinations.get(draft.destination);
                    let combo = video::combo(
                        ui,
                        "video-folder",
                        selected
                            .map(|d| d.name.as_str())
                            .unwrap_or(tr("Choose folder")),
                    )
                    .show_ui(ui, |ui| {
                        for (i, folder) in destinations.iter().enumerate() {
                            ui.selectable_value(&mut draft.destination, i, &folder.name);
                        }
                    });
                    combo.response.on_hover_text(
                        selected
                            .and_then(|d| d.path.as_deref())
                            .unwrap_or(tr("Uses your download folder rules in Preferences.")),
                    );
                },
                &mut draft.queue,
                draft
                    .options
                    .queues
                    .iter()
                    .map(|q| (q.id.as_str(), q.name.as_str(), q.running)),
                &self.background_io.starts,
            );
            if offer.is_some() || playing {
                ui.add_space(8.);
                ui.add_enabled_ui(playing || count == 0, |ui| {
                    ui.square_checkbox(
                        &mut draft.use_tab,
                        tr("Use my browser session for this download"),
                    );
                });
                ui.label(RichText::new(tr("Your browser will request this file using this tab’s session. Keep the tab open until the download finishes.")).small().color(p.muted));
            }
            if let Some(error) = &draft.error {
                ui.colored_label(p.warning, error);
            }
            let status = if single {
                review.items[0]
                    .size
                    .map(bytes)
                    .unwrap_or_else(|| tr("Size unknown").into())
            } else if show_list && !draft.use_tab {
                tf!("{count} selected", count = count)
            } else {
                String::new()
            };
            ui.add_space(4.);
            reload = ui.button(tr("Reload destinations")).clicked();
            Footer::queue((count > 0 && !playing) || draft.use_tab, starts, status)
        });
        if reload {
            let previous = draft.destination();
            match self.store.browser_batch_options() {
                Ok(options) => {
                    draft.destination = options
                        .destinations
                        .iter()
                        .position(|d| d.id == previous)
                        .unwrap_or_default();
                    draft.options = options;
                    draft.error = None;
                }
                Err(error) => draft.error = Some(error.to_string()),
            }
        }
        if matches!(action, Action::Close | Action::Cancel) {
            self.close_browser_video();
        } else if let Some(index) = preview {
            self.choose_review_stream_quality(index);
        } else if action == Action::Submit {
            let approve = offer.is_some() && draft.use_tab;
            self.add_browser_video_files(approve);
        }
    }

    #[cfg(any(test, feature = "screenshot"))]
    pub(super) fn browser_video_sample(&mut self, empty: bool) {
        use download_engine::browser_video::Item;
        let review = Review {
            tiktok_post_fallback: None,
            tiktok_playing_post: None,
            offered_file: None,
            user_agent: None,
            browser_relay: None,
            single_connection: false,
            public_only: false,
            page_url: if empty {
                "https://example.com/watch/no-media"
            } else {
                "https://example.com/watch/nature"
            }
            .into(),
            page_title: if empty {
                tr("Video from a web page")
            } else {
                tr("Nature documentary")
            }
            .into(),
            truncated: false,
            items: if empty {
                vec![]
            } else {
                vec![
                    Item {
                        fallback_urls: Vec::new(),
                        url: "https://example.com/nature-1080p.mp4".into(),
                        filename: "Nature-documentary-1080p.mp4".into(),
                        label: "Video file".into(),
                        kind: Kind::File,
                        size: Some(84_600_000),
                    },
                    Item {
                        fallback_urls: Vec::new(),
                        url: "https://example.com/master.m3u8".into(),
                        filename: "Nature documentary".into(),
                        label: "Quality and audio available in the next step".into(),
                        kind: Kind::Hls,
                        size: None,
                    },
                ]
            },
        };
        let id = format!("video:{}", Uuid::new_v4());
        self.store
            .request_browser_video_review(&id, &review)
            .unwrap();
        self.browser_video = Some(State::new(
            Pending {
                id,
                review,
                remaining_files: false,
                failed_transfer_queue: None,
            },
            &self.queue_id,
            self.store.browser_batch_options().unwrap(),
        ));
        self.dialog = Some(Dialog::BrowserVideo);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::interaction_tests::{click, fixture, frame, text_rect};

    #[test]
    fn video_queue_status_tracks_idle_main_and_scheduled_main_without_reopening() {
        let (_temp, mut app, ctx) = fixture();
        app.store.set_queue_running(MAIN_QUEUE, false).unwrap();
        app.refresh_and_wait();
        app.browser_video_sample(false);
        click(&mut app, &ctx, "Nature-documentary-1080p.mp4");
        let size = egui::vec2(1024., 768.);
        text_rect(
            &frame(&mut app, &ctx, size, vec![]),
            "Ready to download · 1 selected",
        );
        let now = jiff::Timestamp::now().as_second();
        app.store
            .schedule_queue(MAIN_QUEUE, now + 3600, now)
            .unwrap();
        app.refresh_and_wait();
        text_rect(
            &frame(&mut app, &ctx, size, vec![]),
            "Queue paused · 1 selected",
        );
        assert!(app.store.list().unwrap().is_empty());
    }

    #[test]
    fn browser_video_review_renders_small_zero_and_unknown_sizes() {
        let (_temp, mut app, ctx) = fixture();
        app.browser_video_sample(false);
        let viewport = egui::vec2(1024.0, 768.0);
        for (size, label) in [
            (Some(32 * 1024), "32.0 KB"),
            (Some(0), "0 B"),
            (None, "Size unknown"),
        ] {
            app.browser_video.as_mut().unwrap().pending.review.items[0].size = size;
            frame(&mut app, &ctx, viewport, vec![]);
            let output = frame(&mut app, &ctx, viewport, vec![]);
            assert!(
                egui::Rect::from_min_size(egui::Pos2::ZERO, viewport)
                    .contains_rect(text_rect(&output, label))
            );
        }
    }

    #[test]
    fn a_single_video_shows_the_site_its_file_comes_from() {
        let (_temp, mut app, ctx) = fixture();
        app.browser_video_sample(false);
        let review = &mut app.browser_video.as_mut().unwrap().pending.review;
        review.items.truncate(1);
        review.items[0].url = "https://files.other.example/a/Nature.mp4".into();
        app.browser_video.as_mut().unwrap().selected.truncate(1);
        for size in [egui::vec2(860.0, 600.0), egui::vec2(1280.0, 860.0)] {
            frame(&mut app, &ctx, size, vec![]);
            let output = frame(&mut app, &ctx, size, vec![]);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            for label in ["files.other.example", "Add to queue"] {
                assert!(screen.contains_rect(text_rect(&output, label)), "{label}");
            }
        }
    }

    #[test]
    fn browser_video_review_fits_both_themes_with_populated_and_empty_states() {
        for dark in [true, false] {
            for empty in [true, false] {
                let (_temp, mut app, ctx) = fixture();
                app.interface.appearance = if dark {
                    Appearance::Dark
                } else {
                    Appearance::Light
                };
                app.configure_appearance(&ctx);
                app.browser_video_sample(empty);
                for size in [egui::vec2(860.0, 600.0), egui::vec2(1280.0, 860.0)] {
                    frame(&mut app, &ctx, size, vec![]);
                    let output = frame(&mut app, &ctx, size, vec![]);
                    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                    let labels = if empty {
                        vec!["Download video", "No supported video found", "×"]
                    } else {
                        vec![
                            "Download video",
                            "Choose quality",
                            "Queue",
                            "Save to",
                            "Add to queue",
                            "×",
                        ]
                    };
                    for label in labels {
                        assert!(
                            screen.contains_rect(text_rect(&output, label)),
                            "{label} outside {size:?}"
                        );
                    }
                }
                assert!(app.store.list().unwrap().is_empty());
                click(&mut app, &ctx, "×");
                assert!(app.dialog.is_none());
                assert!(app.store.next_browser_video_review().unwrap().is_none());
                assert!(app.store.list().unwrap().is_empty());
            }
        }
    }

    #[test]
    fn browser_video_review_requires_selection_and_keeps_errors_for_retry() {
        let (_temp, mut app, ctx) = fixture();
        let now = jiff::Timestamp::now().as_second();
        app.store
            .schedule_queue(MAIN_QUEUE, now + 3600, now)
            .unwrap();
        app.browser_video_sample(false);
        click(&mut app, &ctx, "Add to queue");
        assert!(app.store.list().unwrap().is_empty());
        click(&mut app, &ctx, "Nature-documentary-1080p.mp4");
        let draft = app.browser_video.as_mut().unwrap();
        assert!(draft.selected[0]);
        draft.queue = "missing".into();
        click(&mut app, &ctx, "Add to queue");
        assert!(app.browser_video.as_ref().unwrap().error.is_some());
        assert!(app.store.list().unwrap().is_empty());
        app.browser_video.as_mut().unwrap().queue = MAIN_QUEUE.into();
        click(&mut app, &ctx, "Add to queue");
        assert!(app.dialog.is_none());
        let jobs = app.store.list().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].name, "Nature-documentary-1080p.mp4");
        assert!(jobs[0].hls.is_none());
        assert!(app.store.next_browser_video_review().unwrap().is_none());
    }

    fn open_tab_offer(app: &mut Desktop, ctx: &egui::Context, tiktok: bool) {
        app.browser_video_sample(true);
        let sample = app.browser_video.take().unwrap().pending;
        app.store.dismiss_browser_video_review(&sample.id).unwrap();
        let mut review = sample.review;
        let (page, origin, filename) = if tiktok {
            (
                "https://www.tiktok.com/foryou",
                "https://v16.tiktok.com",
                "TikTok 22.mp4",
            )
        } else {
            (
                "https://example.test/watch",
                "https://example.test",
                "Export.mp4",
            )
        };
        review.page_url = page.into();
        review.offered_file = Some(download_engine::browser_video::OfferedFile {
            url: format!("{origin}/export22.mp4"),
            filename: filename.into(),
            post: tiktok.then(|| "https://www.tiktok.com/@creator/video/22".into()),
            confirm_in_tab: false,
            session: download_engine::browser_relay::Session {
                page: review.page_url.clone(),
                origins: vec![origin.into()],
                port: 42000,
                token: Uuid::new_v4(),
                expires: jiff::Timestamp::now().as_second() + 120,
            },
        });
        app.store
            .request_browser_video_review(&format!("video:{}", Uuid::new_v4()), &review)
            .unwrap();
        app.dialog = None;
        app.browser_video_request_check = Instant::now() - Duration::from_secs(2);
        app.poll_browser_video_requests(ctx);
        app.wait_for_io();
        assert_eq!(app.dialog, Some(Dialog::BrowserVideo));
        assert!(app.hls.is_none() && app.store.list().unwrap().is_empty());
    }

    #[test]
    fn browser_video_session_default_respects_site_and_saved_preference() {
        let (_temp, mut app, ctx) = fixture();
        app.store.set_queue_running(MAIN_QUEUE, false).unwrap();
        open_tab_offer(&mut app, &ctx, false);
        assert!(!app.browser_video.as_ref().unwrap().use_tab);
        click(&mut app, &ctx, "Add to queue");
        assert!(app.store.list().unwrap().is_empty());
        click(&mut app, &ctx, "×");

        app.open_preferences_window();
        click(&mut app, &ctx, "Browser & AI");
        click(&mut app, &ctx, "Use browser session for TikTok");
        click(&mut app, &ctx, "Save");
        assert!(
            !app.store
                .interface_preferences()
                .unwrap()
                .tiktok_browser_session
        );
        open_tab_offer(&mut app, &ctx, true);
        assert!(!app.browser_video.as_ref().unwrap().use_tab);
        click(&mut app, &ctx, "Add to queue");
        assert!(app.store.list().unwrap().is_empty());
        click(&mut app, &ctx, "Use my browser session for this download");
        click(&mut app, &ctx, "Add to queue");
        let jobs = app.store.list().unwrap();
        assert_eq!(jobs.len(), 1);
        assert!(jobs[0].tab_file.is_some());
        assert!(!app.interface.tiktok_browser_session);
    }

    #[test]
    fn scrolled_browser_video_offer_opens_download_without_a_second_post_lookup() {
        let (_temp, mut app, ctx) = fixture();
        app.store.set_queue_running(MAIN_QUEUE, false).unwrap();
        open_tab_offer(&mut app, &ctx, true);
        assert!(app.browser_video.as_ref().unwrap().use_tab);
        click(&mut app, &ctx, "Add to queue");
        let jobs = app.store.list().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].name, "TikTok 22.mp4");
        assert!(jobs[0].tab_file.is_some());

        // A paused tab file must not expose controls for replacing its URL
        // or credentials. A normal MP4 still has both actions.
        let mut paused = jobs[0].clone();
        paused.status = download_engine::model::Status::Paused;
        for tab_bound in [true, false] {
            if !tab_bound {
                paused.tab_file = None;
            }
            let mut menu = ctx.run_ui(Default::default(), |ui| app.file_menu(ui, &paused));
            menu.textures_delta.clear();
            text_rect(&menu, "Speed limit");
            for label in ["Update download link", "Authentication"] {
                let visible = menu.shapes.iter().any(|shape| {
                    matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == label)
                });
                assert_eq!(visible, !tab_bound, "{label}");
            }
        }
    }

    #[test]
    fn incoming_browser_review_waits_for_existing_dialog_and_stays_pending_until_dismissed() {
        let (_temp, mut app, ctx) = fixture();
        app.browser_video_sample(false);
        app.browser_video = None;
        app.dialog = Some(Dialog::About);
        app.poll_browser_video_requests(&ctx);
        app.wait_for_io();
        assert_eq!(app.dialog, Some(Dialog::About));
        app.dialog = None;
        app.poll_browser_video_requests(&ctx);
        app.wait_for_io();
        assert_eq!(app.dialog, Some(Dialog::BrowserVideo));
        assert!(app.store.next_browser_video_review().unwrap().is_some());
        click(&mut app, &ctx, "×");
        assert!(app.store.next_browser_video_review().unwrap().is_none());
    }

    #[test]
    fn browser_stream_choice_opens_existing_quality_picker_without_a_download() {
        let (_temp, mut app, ctx) = fixture();
        app.browser_video_sample(false);
        let old = app.browser_video.take().unwrap();
        app.store
            .dismiss_browser_video_review(&old.pending.id)
            .unwrap();
        let mut pending = old.pending;
        pending.id = format!("video:{}", Uuid::new_v4());
        pending.review.items[1].url = "http://127.0.0.1:1/master.m3u8".into();
        app.store
            .request_browser_video_review(&pending.id, &pending.review)
            .unwrap();
        app.browser_video = Some(State::new(
            pending,
            MAIN_QUEUE,
            app.store.browser_batch_options().unwrap(),
        ));
        click(&mut app, &ctx, "Nature-documentary-1080p.mp4");
        click(&mut app, &ctx, "Choose quality");
        assert_eq!(app.dialog, Some(Dialog::Hls));
        assert!(app.store.list().unwrap().is_empty());
        assert!(app.browser_video.is_none());
        click(&mut app, &ctx, "Back");
        assert!(app.hls.is_none());
        assert!(app.browser_video.as_ref().unwrap().selected[0]);
        click(&mut app, &ctx, "Add to queue");
        assert!(app.dialog.is_none());
        assert_eq!(
            app.store.list().unwrap()[0].name,
            "Nature-documentary-1080p.mp4"
        );
        assert!(app.store.next_browser_video_review().unwrap().is_none());
    }

    #[test]
    fn a_review_holding_one_stream_and_nothing_else_opens_its_quality_picker_at_once() {
        let (_temp, mut app, ctx) = fixture();
        app.browser_video_sample(false);
        let sample = app.browser_video.take().unwrap().pending;
        app.store.dismiss_browser_video_review(&sample.id).unwrap();
        app.dialog = None;
        let file = sample.review.items[0].clone();
        let mut stream = sample.review.items[1].clone();
        stream.url = "http://127.0.0.1:1/master.m3u8".into();
        let review = |app: &Desktop, items: Vec<_>, truncated: bool| {
            let pending = Pending {
                id: format!("video:{}", Uuid::new_v4()),
                remaining_files: false,
                review: download_engine::browser_video::Review {
                    items,
                    truncated,
                    ..sample.review.clone()
                },
                failed_transfer_queue: None,
            };
            app.store
                .request_browser_video_review(&pending.id, &pending.review)
                .unwrap();
            State::new(
                pending,
                MAIN_QUEUE,
                app.store.browser_batch_options().unwrap(),
            )
        };

        let state = review(&app, vec![stream.clone()], false);
        app.open_browser_findings(state, None);
        assert_eq!(app.dialog, Some(Dialog::Hls));
        assert!(app.browser_video.is_none());
        // Preview is not a dismissal. The relay cannot be released yet.
        assert!(app.store.next_browser_video_review().unwrap().is_some());
        assert!(app.store.list().unwrap().is_empty());
        app.close_hls();
        app.wait_for_io();
        assert!(app.store.next_browser_video_review().unwrap().is_none());
        assert!(app.dialog.is_none());

        // Anything to choose between, or to read, keeps the list.
        let mut other = stream.clone();
        other.url = "http://127.0.0.1:1/other.m3u8".into();
        for (items, truncated, error) in [
            (vec![file.clone(), stream.clone()], false, None),
            (vec![stream.clone(), other], false, None),
            (vec![file.clone()], false, None),
            (vec![stream.clone()], true, None),
            (vec![stream.clone()], false, Some("The page reader failed.")),
        ] {
            let state = review(&app, items, truncated);
            app.open_browser_findings(state, error);
            assert_eq!(
                app.dialog,
                Some(Dialog::BrowserVideo),
                "truncated={truncated} error={error:?}"
            );
            let shown = app.browser_video.as_ref().unwrap().error.as_deref();
            assert_eq!(
                shown.is_some_and(|text| text.contains("The page reader failed.")),
                error.is_some()
            );
            assert!(app.close_browser_video());
        }

        // The message stays readable, and the stream is one click away as before.
        let state = review(&app, vec![stream.clone()], false);
        app.open_browser_findings(state, Some("The page reader failed."));
        click(&mut app, &ctx, "Choose quality");
        assert_eq!(app.dialog, Some(Dialog::Hls));
        app.close_hls();

        // A review that expired in the meantime stays on the list and says why.
        let state = review(&app, vec![stream], false);
        app.store
            .dismiss_browser_video_review(&state.pending.id)
            .unwrap();
        app.open_browser_findings(state, None);
        assert_eq!(app.dialog, Some(Dialog::BrowserVideo));
        let shown = app.browser_video.as_ref().unwrap().error.as_deref();
        assert!(shown.is_some_and(|text| text.contains("expired")));
        assert!(app.hls.is_none());
    }
}
