use super::*;
use crate::desktop::video_dialog::{self as video, Action, Footer};

// A resolution may have several encodings. Keep the reader's original indices and
// preferred order. Streams without dimensions must never collapse into one option.
fn quality_groups(variants: &[service::Variant], selected: usize) -> Vec<usize> {
    let mut groups: Vec<usize> = Vec::new();
    let mut dimensions = HashMap::<_, usize>::new();
    for (i, variant) in variants.iter().enumerate() {
        if let Some(size) = variant.resolution {
            let pos = *dimensions.entry(size).or_insert(groups.len());
            if let Some(choice) = groups.get_mut(pos) {
                if i == selected
                    || (*choice != selected
                        && variants[*choice].unsupported.is_some()
                        && variant.unsupported.is_none())
                {
                    *choice = i;
                }
                continue;
            }
        }
        groups.push(i);
    }
    groups
}

fn quality_size(draft: &State, index: usize) -> Option<String> {
    if let Some(listing) = draft.inspection.as_ref().and_then(|i| i.tiktok.as_ref()) {
        return listing.file_size(index).map(bytes);
    }
    if index == draft.selected
        && let Some(playlist) = &draft.preview
    {
        return playlist.estimated_size().map(|n| format!("~{}", bytes(n)));
    }
    let inspection = draft.inspection.as_ref()?;
    let variant = inspection.variants.get(index)?;
    if variant.unsupported.is_some() {
        return None;
    }
    let audio = if index == draft.selected {
        draft.audio_selected
    } else {
        variant.default_audio()
    };
    inspection
        .estimated_variant_size(index, audio, draft.duration_ms)
        .map(|n| format!("~{}", bytes(n)))
}

fn qualities(ui: &mut egui::Ui, p: Palette, draft: &State) -> Option<usize> {
    let variants = &draft.inspection.as_ref()?.variants;
    if variants.is_empty() {
        return None;
    }
    let groups = quality_groups(variants, draft.selected);
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.strong(tr("Video quality"));
        if let Some((w, h)) = variants[draft.selected].resolution {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("{w} × {h}")).color(p.muted).small());
            });
        }
    });
    // Keep the estimate on the same line and balance the rows for 5–6 choices.
    let max_cols = ((ui.available_width() + 6.0) / 152.0).floor().max(1.) as usize;
    let rows = groups.len().div_ceil(max_cols);
    let cols = groups.len().div_ceil(rows);
    let hint_color = p.muted.lerp_to_gamma(p.text, 0.4);
    let mut clicked = None;
    let mut heights = HashMap::new();
    for &(w, h) in groups
        .iter()
        .filter_map(|&i| variants[i].resolution.as_ref())
    {
        *heights.entry(w.min(h)).or_insert(0usize) += 1;
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        ui.spacing_mut().button_padding.x = 20.;
        let width = (ui.available_width() - 6. * (cols - 1) as f32) / cols as f32;
        for row in groups.chunks(cols) {
            ui.horizontal(|ui| {
                for &i in row {
                    let v = &variants[i];
                    let label = match v.resolution {
                        Some((w, h)) if heights[&w.min(h)] > 1 => format!("{w}×{h}"),
                        Some((w, h)) => format!("{}p", w.min(h)),
                        None if v.bandwidth > 0 => format!("{:.1} Mb/s", v.bandwidth as f64 / 1e6),
                        _ => format!("#{}", i + 1),
                    };
                    let active = draft.selected == i;
                    let text =
                        RichText::new(label)
                            .strong()
                            .color(if active { p.accent } else { p.text });
                    let size = quality_size(draft, i);
                    let button = match &size {
                        Some(hint) => {
                            egui::Button::new((text, RichText::new(hint).small().color(hint_color)))
                        }
                        None => egui::Button::new(text),
                    }
                    .truncate()
                    .corner_radius(6)
                    .fill(if active {
                        p.accent.gamma_multiply(0.15)
                    } else {
                        p.surface
                    })
                    .stroke(egui::Stroke::new(
                        1.,
                        if active { p.accent } else { p.border },
                    ));
                    let response = ui.add_sized([width, 34.], button).on_hover_ui(|ui| {
                        ui.label(v.label());
                        if let Some(size) = size {
                            ui.label(size);
                        }
                    });
                    if active {
                        video::check(
                            ui,
                            response.rect.left_center() + egui::vec2(12., 0.),
                            p.accent,
                        );
                    }
                    if response.clicked() {
                        clicked = Some(i);
                    }
                }
            });
        }
    });
    clicked
}

fn source(draft: &State) -> String {
    let mut source = video::site(draft.page.as_deref().unwrap_or(&draft.url));
    if let Some(playlist) = &draft.preview {
        let seconds = playlist.duration_ms / 1000;
        if seconds >= 3600 {
            source.push_str(&format!(
                " · {}:{:02}:{:02}",
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            ));
        } else {
            source.push_str(&format!(" · {}:{:02}", seconds / 60, seconds % 60));
        }
    } else if let Ok(id) = download_engine::youtube::video_id(&draft.url) {
        source.push_str(&format!(" · {id}"));
    }
    source
}

fn loading(ui: &mut egui::Ui, p: Palette, task: &Task) -> Footer {
    if let Some(retry) = task.retry {
        let seconds = retry
            .deadline
            .saturating_duration_since(Instant::now())
            .as_secs_f32()
            .ceil() as u64;
        let detail = if seconds > 0 {
            format!(
                "{} / {} · {}",
                retry.attempt,
                retry.total,
                tf!("Retry in {seconds}s", seconds = seconds)
            )
        } else {
            tr("Loading video qualities…").into()
        };
        video::message(ui, p, true, tr("YouTube redirected this Short"), &detail);
        return Footer {
            primary: None,
            cancel: tr("Stop retrying"),
            status: String::new(),
        };
    }
    let title = if task.inspecting {
        tr("Loading video qualities…")
    } else {
        tr("Updating preview…")
    };
    if task.inspecting {
        video::message(ui, p, true, title, "");
    }
    Footer {
        primary: None,
        cancel: tr("Cancel reading"),
        status: if task.inspecting {
            String::new()
        } else {
            title.into()
        },
    }
}

impl State {
    fn show_error(&mut self, ui: &mut egui::Ui, p: Palette) {
        if let Some(error) = &self.error {
            ui.add_space(6.);
            video::message(
                ui,
                p,
                false,
                if self.preview.is_some() {
                    tr("Cannot add download")
                } else {
                    tr("Couldn’t load video")
                },
                error,
            );
            if let Some(post) = self.failed_browser_post()
                && ui
                    .add_enabled(
                        self.opening_post.is_none(),
                        egui::Button::new(tr("Open this post in your browser")),
                    )
                    .clicked()
            {
                let post = post.to_owned();
                match background_io::Task::spawn(Some(ui.ctx().clone()), move || {
                    download_engine::tiktok::open_browser_post(&post)
                }) {
                    Ok(task) => self.opening_post = Some(task),
                    Err(error) => self.error = Some(format!("{error:#}")),
                }
            }
        }
    }

    fn choices(
        &mut self,
        ui: &mut egui::Ui,
        p: Palette,
        picker: &mut folder_picker::FolderPicker,
        queues: &[DownloadQueue],
        starts: &HashMap<String, bool>,
    ) -> (bool, Option<bool>) {
        if self.inspection.is_none() && self.preview.is_none() {
            return (false, None);
        }
        let variants = self
            .inspection
            .as_ref()
            .map_or(&[][..], |i| i.variants.as_slice());
        let before = (self.selected, self.audio_selected);
        if let Some(playlist) = &self.preview {
            let suffix = format!(".{}", playlist.output_extension());
            let mut stem = self
                .name
                .strip_suffix(&suffix)
                .unwrap_or(&self.name)
                .to_owned();
            video::filename(ui, p, &suffix, Some(&mut stem));
            self.name = format!("{stem}{suffix}");
        } else if !self.name.is_empty() {
            // Keep the quality buttons under the pointer as a replacement loads.
            video::filename(ui, p, &self.name, None);
        } else if let Some(title) = &self.title {
            ui.add(egui::Label::new(RichText::new(title).strong()).truncate())
                .on_hover_text(title);
        }
        let picked = qualities(ui, p, self);
        let mut requested = picked.is_some();
        if let Some(index) = picked {
            self.selected = index;
            self.chosen_resolution = resolution(&variants[index]);
        }
        if self.selected != before.0 {
            self.audio_selected = variants[self.selected].default_audio();
        }
        let variant = variants.get(self.selected);
        let tracks = variant.map_or(&[][..], |v| v.audio.as_slice());
        let audio = (!tracks.is_empty()).then_some(|ui: &mut egui::Ui| {
            video::combo(ui, "video-audio", &tracks[self.audio_selected].label()).show_ui(
                ui,
                |ui| {
                    for (i, track) in tracks.iter().enumerate() {
                        requested |= ui
                            .selectable_value(&mut self.audio_selected, i, track.label())
                            .clicked();
                    }
                },
            );
        });
        let mut browse = false;
        let queue_starts = video::settings(
            ui,
            audio,
            |ui| {
                let automatic = tr("Automatic folders");
                let selected = if self.folder.is_empty() {
                    automatic
                } else {
                    &self.folder
                };
                let response = video::combo(ui, "video-folder", selected).show_ui(ui, |ui| {
                    if ui
                        .selectable_label(self.folder.is_empty(), automatic)
                        .clicked()
                    {
                        self.folder.clear();
                    }
                    browse = ui.button(tr("Browse…")).clicked();
                });
                response.response.on_hover_text(if self.folder.is_empty() {
                    tr("Uses your download folder rules in Preferences.")
                } else {
                    &self.folder
                });
            },
            &mut self.queue,
            queues
                .iter()
                .map(|q| (q.id.as_str(), q.name.as_str(), q.running)),
            starts,
        );
        if browse {
            match picker.choose_titled(
                &self.folder,
                &self.store.paths.downloads,
                tr("Select download folder"),
            ) {
                Ok(Some(folder)) => {
                    self.folder = folder;
                    self.error = None;
                }
                Ok(None) => {}
                Err(error) => {
                    self.error = Some(tf!("Cannot choose folder: {failure}", failure = error))
                }
            }
        }
        ui.add_space(6.0);
        let before_encoding = self.selected;
        let selected_size = self
            .advanced_open
            .then(|| quality_size(self, self.selected))
            .flatten();
        let details = egui::CollapsingHeader::new(tr("Advanced"))
            .id_salt("video-advanced")
            .open(Some(self.advanced_open))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if let Some(variant) = variant {
                    ui.label(tr("Quality"));
                    video::combo(ui, "video-encoding", &variant.label()).show_ui(ui, |ui| {
                        for (index, choice) in variants.iter().enumerate() {
                            if ui
                                .selectable_value(
                                    &mut self.selected,
                                    index,
                                    format!("{} · #{}", choice.label(), index + 1),
                                )
                                .clicked()
                            {
                                requested = true;
                                self.chosen_resolution = resolution(choice);
                            }
                        }
                    });
                }
                if let Some(playlist) = &self.preview {
                    if variants.is_empty() {
                        ui.label(&playlist.quality);
                    }
                    let seconds = playlist.duration_ms / 1000;
                    let summary = selected_size
                        .map(|size| format!(" · {size}"))
                        .unwrap_or_default();
                    ui.label(tf!(
                        "{}:{:02}:{:02} · {} segments{size_summary} · {}",
                        seconds / 3600,
                        (seconds / 60) % 60,
                        seconds % 60,
                        playlist.media_count(),
                        playlist.output_label(),
                        size_summary = summary
                    ));
                    if let Some(audio) = &playlist.audio
                        && tracks.is_empty()
                    {
                        ui.label(tf!(
                            "Audio: {}{}",
                            audio.name,
                            audio
                                .language
                                .as_ref()
                                .map(|v| format!(" · {v}"))
                                .unwrap_or_default()
                        ));
                    } else if playlist.audio.is_none() && playlist.dash.is_some() {
                        ui.label(tr("Audio: none in manifest"));
                    }
                }
                ui.label(
                    RichText::new(tr(
                        "Public finished streams only · Separate audio merges without re-encoding.",
                    ))
                    .small()
                    .color(p.muted),
                );
                picker.field(
                    ui,
                    &mut self.folder,
                    &self.store.paths.downloads,
                    &mut self.error,
                );
            });
        if details.header_response.clicked() {
            self.advanced_open = !self.advanced_open;
            ui.ctx().request_repaint();
        }
        if self.advanced_open
            && (details.header_response.clicked() || !details.fully_open())
            && let Some(body) = details.body_response
        {
            body.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
        }
        if before_encoding != self.selected {
            self.audio_selected = variants[self.selected].default_audio();
        }
        let supported = variants
            .get(self.selected)
            .is_some_and(|v| v.unsupported.is_none());
        if let Some(reason) = variants
            .get(self.selected)
            .and_then(|v| v.unsupported.as_deref())
        {
            ui.colored_label(p.warning, reason);
        }
        let changed = before != (self.selected, self.audio_selected);
        if changed {
            self.invalidate_preview();
        }
        if supported && (changed || (requested && self.preview.is_none() && self.task.is_none())) {
            self.start(false);
        }
        (supported, queue_starts)
    }

    pub(super) fn render(
        &mut self,
        ctx: &egui::Context,
        p: Palette,
        picker: &mut folder_picker::FolderPicker,
        queues: &[DownloadQueue],
        starts: &HashMap<String, bool>,
    ) -> Action {
        let editing = self.editing.is_some();
        let initial = self.task.is_none()
            && self.inspection.is_none()
            && self.error.is_none()
            && self.preview.is_none();
        let subtitle = if initial { String::new() } else { source(self) };
        let link = if editing || self.can_go_back() {
            Some(tr("Back"))
        } else if initial {
            None
        } else {
            Some(tr("Change link"))
        };
        let mut enter = false;
        let mut retarget = false;
        let result = video::show(ctx, p, &subtitle, link, self.saving.is_some(), |ui| {
            if editing || initial {
                ui.strong(tr("Video URL"));
                let entry = self.editing.as_mut().unwrap_or(&mut self.url);
                let field = ui.add(
                    view::line_edit(entry)
                        .desired_width(f32::INFINITY)
                        .char_limit(16384)
                        .hint_text("https://…"),
                );
                retarget = field.changed() && !editing;
                let valid = !entry.trim().is_empty();
                enter =
                    valid && field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.label(
                    RichText::new(tr(
                        "Public finished streams only · Separate audio merges without re-encoding.",
                    ))
                    .small()
                    .color(p.muted),
                );
                return Footer {
                    primary: Some((tr("Load video qualities"), valid)),
                    cancel: tr("Cancel"),
                    status: String::new(),
                };
            }
            if self
                .stream_review
                .as_ref()
                .is_some_and(|(state, _)| state.has_checked_files())
            {
                ui.label(tr("Add the stream first, then confirm the checked files."));
            }
            let (supported, queue_starts) = self.choices(ui, p, picker, queues, starts);
            if self.browser_relay.is_some() {
                ui.label(
                    RichText::new(tr("Keep the video tab open until the download finishes."))
                        .small()
                        .color(p.muted),
                );
            }
            self.show_error(ui, p);
            if let Some(task) = &self.task {
                return loading(ui, p, task);
            }
            if self.preview.is_some() {
                let valid = self
                    .name
                    .rsplit_once('.')
                    .is_some_and(|(stem, _)| !stem.trim().is_empty());
                let size = quality_size(self, self.selected).unwrap_or_default();
                let mut footer = Footer::queue(valid, queue_starts, size);
                if self.error.is_some() || !valid {
                    footer.status.clear();
                }
                return footer;
            }
            Footer {
                primary: Some((
                    if self.error.is_some() {
                        tr("Try again")
                    } else {
                        tr("Load video qualities")
                    },
                    self.inspection.is_none() || supported,
                )),
                cancel: tr("Cancel"),
                status: String::new(),
            }
        });
        if retarget {
            return Action::Retarget;
        }
        if enter && result == Action::None {
            Action::Submit
        } else {
            result
        }
    }
}
