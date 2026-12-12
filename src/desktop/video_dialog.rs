//! One video review surface. The owners keep their validated selections and receipts.
use super::*;
use egui::{Align, Layout, Stroke, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Action {
    #[default]
    None,
    Close,
    Link,
    Cancel,
    Retarget,
    Submit,
}

pub(super) struct Footer {
    pub primary: Option<(&'static str, bool)>,
    pub cancel: &'static str,
    pub status: String,
}

impl Footer {
    pub fn queue(enabled: bool, starts: Option<bool>, detail: String) -> Self {
        let state = match starts {
            None => tr("Choose queue"),
            Some(false) => tr("Queue paused"),
            Some(true) if enabled => tr("Ready to download"),
            Some(true) => "",
        };
        let status = match (state, detail.is_empty()) {
            ("", _) => detail,
            (_, true) => state.to_owned(),
            _ => format!("{state} · {detail}"),
        };
        Self {
            primary: Some((tr("Add to queue"), enabled)),
            cancel: tr("Cancel"),
            status,
        }
    }
}

pub(super) fn site(value: &str) -> String {
    validate_url(value)
        .ok()
        .and_then(|url| {
            let host = url.host_str()?;
            let name = match host.trim_start_matches("www.") {
                "youtube.com" | "m.youtube.com" if url.path().starts_with("/shorts/") => {
                    "YouTube Shorts"
                }
                "youtube.com" | "m.youtube.com" | "youtu.be" => "YouTube",
                "tiktok.com" => "TikTok",
                "bilibili.com" => "Bilibili",
                "twitch.tv" => "Twitch",
                other => other,
            };
            Some(name.to_string())
        })
        .unwrap_or_default()
}

pub(super) fn show(
    ctx: &egui::Context,
    p: Palette,
    source: &str,
    link: Option<&str>,
    saving: bool,
    body: impl FnOnce(&mut egui::Ui) -> Footer,
) -> Action {
    let mut action = Action::None;
    let result = form_dialog::modal("download-video", p).show(ctx, |ui| {
        if saving {
            ui.disable();
        }
        ui.set_width((ctx.content_rect().width() - 76.0).clamp(260.0, 668.0));
        ui.style_mut()
            .text_styles
            .insert(egui::TextStyle::Heading, egui::FontId::proportional(20.0));
        ui.spacing_mut().interact_size.y = view::CONTROL_HEIGHT;
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), egui::Sense::hover());
            form_dialog::mark(ui, rect, form_dialog::Icon::Symbol("\u{e714}"));
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if view::dialog_header_enabled(ui, tr("Download video"), !saving) {
                    action = Action::Close;
                }
                if !source.is_empty() || link.is_some() {
                    ui.horizontal(|ui| {
                        let reserve = link.map_or(0.0, |s| view::button_width(ui, s) + 12.0);
                        ui.scope(|ui| {
                            ui.set_max_width((ui.available_width() - reserve).max(50.0));
                            ui.add(
                                egui::Label::new(RichText::new(source).small().color(p.muted))
                                    .truncate(),
                            )
                            .on_hover_text(source);
                        });
                        if let Some(text) = link
                            && ui.link(RichText::new(text).color(p.accent)).clicked()
                        {
                            action = Action::Link;
                        }
                    });
                }
            });
        });
        ui.add_space(6.0);
        ui.separator();
        let footer = egui::ScrollArea::vertical()
            .id_salt("video-body")
            .max_height((ctx.content_rect().height() - 188.0).max(100.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.add_space(9.0);
                let footer = body(ui);
                ui.add_space(9.0);
                footer
            })
            .inner;
        form_dialog::controls(ui, |ui| {
            if let Some((text, enabled)) = footer.primary
                && form_dialog::primary_enabled(
                    ui,
                    enabled && !saving,
                    if saving { tr("Adding…") } else { text },
                )
                .clicked()
            {
                action = Action::Submit;
            }
            if form_dialog::secondary_button(ui, footer.cancel).clicked() {
                action = Action::Cancel;
            }
            if !footer.status.is_empty() && ui.available_width() > 25.0 {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(&footer.status).small().color(p.muted))
                            .truncate(),
                    )
                    .on_hover_text(&footer.status);
                });
            }
        });
    });
    if saving {
        ctx.request_repaint_after(Duration::from_millis(16));
        Action::None
    } else if result.should_close() {
        Action::Close
    } else {
        action
    }
}

pub(super) fn check(ui: &egui::Ui, center: egui::Pos2, ink: Color32) {
    ui.painter().add(egui::Shape::line(
        vec![
            center + vec2(-4., 0.),
            center + vec2(-1., 3.),
            center + vec2(4., -3.),
        ],
        Stroke::new(1.5, ink),
    ));
}

pub(super) fn message(ui: &mut egui::Ui, p: Palette, busy: bool, title: &str, detail: &str) {
    let accent = if busy { p.accent } else { p.warning };
    egui::Frame::new()
        .inner_margin(14)
        .corner_radius(8)
        .fill(accent.gamma_multiply(0.055))
        .stroke(Stroke::new(1.0, accent.gamma_multiply(0.45)))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_top(|ui| {
                if busy {
                    ui.add(egui::Spinner::new().size(19.0).color(accent));
                } else {
                    ui.label(RichText::new("!").size(18.0).strong().color(accent));
                }
                ui.vertical(|ui| {
                    ui.strong(title);
                    if !detail.is_empty() {
                        ui.add(egui::Label::new(detail).wrap());
                    }
                });
            });
        });
}

pub(super) fn field_frame(p: Palette) -> egui::Frame {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(10, 4))
        .corner_radius(6)
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
}

pub(super) fn filename(ui: &mut egui::Ui, p: Palette, name: &str, edit: Option<&mut String>) {
    ui.strong(tr("File name"));
    field_frame(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.set_min_height(28.0);
            if let Some(stem) = edit {
                let width = (ui.available_width() - view::button_width(ui, name) - 15.0).max(60.0);
                let text = ui.add(
                    view::line_edit(stem)
                        .id_salt("video-file-stem")
                        .frame(egui::Frame::NONE)
                        .desired_width(width)
                        .char_limit(160usize.saturating_sub(name.len())),
                );
                if text.has_focus() {
                    ui.painter().hline(
                        text.rect.x_range(),
                        text.rect.bottom(),
                        Stroke::new(1., p.accent),
                    );
                }
                ui.separator();
                ui.label(RichText::new(name).color(p.muted));
            } else {
                ui.add(egui::Label::new(name).truncate())
                    .on_hover_text(name);
            }
        });
    });
}

pub(super) fn combo(ui: &egui::Ui, id: &'static str, selected: &str) -> egui::ComboBox {
    egui::ComboBox::from_id_salt(id)
        .width(ui.available_width())
        .truncate()
        .selected_text(selected)
}

/// Optional audio, then destination and queue. Stack at narrow widths.
pub(super) fn settings<'a>(
    ui: &mut egui::Ui,
    audio: Option<impl FnOnce(&mut egui::Ui)>,
    save_to: impl FnOnce(&mut egui::Ui),
    queue: &mut String,
    choices: impl Iterator<Item = (&'a str, &'a str, bool)> + Clone,
    starts: &HashMap<String, bool>,
) -> Option<bool> {
    fn field(ui: &mut egui::Ui, title: &str, render: impl FnOnce(&mut egui::Ui)) {
        ui.strong(title);
        ui.spacing_mut().interact_size.y = 34.0;
        render(ui);
    }
    // An idle Main queue can start automatically. Use the same snapshot as Add URL.
    let starts_now = |id: &str, running| starts.get(id).copied().unwrap_or(running);
    let label = |(id, name, running): (&str, &str, bool)| {
        let mut text = display_queue_name(id, name).to_owned();
        if !starts_now(id, running) {
            text.push_str(" · ");
            text.push_str(tr("paused"));
        }
        text
    };
    let pick_queue = |ui: &mut egui::Ui| {
        let selected = choices.clone().find(|(id, _, _)| *id == queue).map(label);
        combo(
            ui,
            "video-queue",
            selected.as_deref().unwrap_or(tr("Choose queue")),
        )
        .show_ui(ui, |ui| {
            for item in choices.clone() {
                ui.selectable_value(queue, item.0.to_owned(), label(item));
            }
        });
    };
    ui.add_space(10.0);
    let count = if audio.is_some() { 3 } else { 2 };
    if ui.available_width() < 166.0 * count as f32 {
        if let Some(audio) = audio {
            ui.scope(|ui| field(ui, tr("Audio track"), audio));
        }
        ui.scope(|ui| field(ui, tr("Save to"), save_to));
        ui.scope(|ui| field(ui, tr("Queue"), pick_queue));
    } else {
        ui.columns(count, |cols| {
            if let Some(audio) = audio {
                field(&mut cols[0], tr("Audio track"), audio);
            }
            field(&mut cols[count - 2], tr("Save to"), save_to);
            field(&mut cols[count - 1], tr("Queue"), pick_queue);
        });
    }
    choices
        .into_iter()
        .find(|(id, _, _)| *id == queue)
        .map(|(id, _, running)| starts_now(id, running))
}
