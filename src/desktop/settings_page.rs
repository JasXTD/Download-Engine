//! Category contents for the staged Preferences popup.
use super::*;
use egui::{Align, Align2, FontId, Layout, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

/// Every row's trailing control (switch, arrow, dropdown or choice) ends this far
/// inside the row, so their right edges line up in any language.
const TRAILING: f32 = 16.0;

/// A control-height slot of `width` that ends at the row's trailing edge.
fn trailing_slot(row: Rect, width: f32) -> Rect {
    Rect::from_min_max(
        pos2(row.right() - TRAILING - width, row.center().y - 15.0),
        pos2(row.right() - TRAILING, row.center().y + 15.0),
    )
}

pub(super) struct Summary {
    loaded: bool,
    proxy: Result<String, String>,
    antivirus: Result<String, String>,
}
impl Default for Summary {
    fn default() -> Self {
        Self {
            loaded: false,
            proxy: Ok(tr("Loading…").into()),
            antivirus: Ok(tr("Loading…").into()),
        }
    }
}

fn section(ui: &mut egui::Ui, p: Palette, label: &str, contents: impl FnOnce(&mut egui::Ui)) {
    ui.label(RichText::new(label).size(11.0).color(p.muted));
    ui.add_space(5.0);
    egui::Frame::new()
        .fill(p.background)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(8)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            contents(ui);
        });
    ui.add_space(16.0);
}

fn peer_csv_picker(
    ui: &mut egui::Ui,
    picker: &mut folder_picker::FolderPicker,
    initial: &std::path::Path,
    title: &str,
    file: &mut Option<PathBuf>,
    error: &mut Option<String>,
) -> bool {
    let mut changed = false;
    ui.push_id(title, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.button(title).clicked() {
                let folder = file
                    .as_deref()
                    .and_then(std::path::Path::parent)
                    .unwrap_or(initial);
                match picker.open_file(title, folder, (tr("CSV files (*.csv)"), "*.csv")) {
                    Ok(Some(path)) => {
                        *file = Some(path);
                        changed = true;
                    }
                    Ok(None) => {}
                    Err(e) => *error = Some(e.to_string()),
                }
            }
            if let Some(path) = file.as_ref() {
                ui.label(path.file_name().unwrap_or_default().to_string_lossy())
                    .on_hover_text(path.display().to_string());
                if ui.small_button(tr("Remove")).clicked() {
                    *file = None;
                    changed = true;
                }
            }
        })
    });
    changed
}

fn row(
    ui: &mut egui::Ui,
    p: Palette,
    title: &str,
    detail: &str,
    glyph: &str,
    summary: &str,
) -> egui::Response {
    row_with(ui, p, title, (detail, p.muted), glyph, summary, 190.0)
}

fn row_with(
    ui: &mut egui::Ui,
    p: Palette,
    title: &str,
    (detail, detail_color): (&str, egui::Color32),
    glyph: &str,
    summary: &str,
    right_width: f32,
) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            if detail.is_empty() { 36.0 } else { 54.0 },
        ),
        Sense::hover(),
    );
    let response = ui.interact(
        rect,
        ui.make_persistent_id(("settings-row", title)),
        Sense::click(),
    );
    if response.clicked() {
        response.request_focus();
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), title)
    });
    let painter = ui.painter();
    if response.hovered() || response.has_focus() {
        painter.rect_filled(rect.shrink(1.0), 6, p.selected);
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect.shrink(1.0),
            6,
            Stroke::new(1.0, p.blue),
            StrokeKind::Inside,
        );
    }
    painter.line_segment(
        [
            rect.left_bottom() + vec2(12.0, 0.0),
            rect.right_bottom() - vec2(12.0, 0.0),
        ],
        Stroke::new(0.5, p.border),
    );
    let icon = Rect::from_center_size(pos2(rect.left() + 28.0, rect.center().y), vec2(30.0, 30.0));
    painter.rect_filled(icon, 6, p.track);
    view::icon(ui, icon.center(), glyph, 15.0, p.muted);
    {
        let mut labels = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    rect.min + vec2(54.0, 10.0),
                    vec2((rect.width() - right_width - 62.0).max(120.0), 42.0),
                ))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        let ui = &mut labels;
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.add(
            egui::Label::new(RichText::new(title).size(13.0).strong())
                .truncate()
                .selectable(false)
                .sense(Sense::hover()),
        )
        .on_hover_text(title);
        if !detail.is_empty() {
            ui.add(
                egui::Label::new(RichText::new(detail).size(11.0).color(detail_color))
                    .truncate()
                    .selectable(false)
                    .sense(Sense::hover()),
            )
            .on_hover_text(detail);
        }
    }
    let summary_rect = Rect::from_min_max(
        pos2(rect.right() - right_width, rect.top() + 14.0),
        pos2(rect.right() - 28.0, rect.bottom() - 14.0),
    );
    ui.new_child(
        egui::UiBuilder::new()
            .max_rect(summary_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    )
    .add(
        egui::Label::new(RichText::new(summary).size(12.0).color(p.muted))
            .truncate()
            .selectable(false)
            .sense(Sense::hover())
            .halign(egui::Align::Max),
    )
    .on_hover_text(summary);
    response
}

fn navigation(
    ui: &mut egui::Ui,
    p: Palette,
    title: &str,
    detail: &str,
    glyph: &str,
    summary: &str,
) -> egui::Response {
    let response = row(ui, p, title, detail, glyph, summary);
    ui.painter().text(
        pos2(response.rect.right() - TRAILING, response.rect.center().y),
        Align2::RIGHT_CENTER,
        "›",
        FontId::proportional(19.0),
        p.muted,
    );
    response
}

/// What router setup has come to, in a line under its switch. Only addresses and the port
/// come from the helper; every word is the app's own.
fn router_line(
    status: Option<download_engine::torrent::RouterStatus>,
    running: bool,
    port: u16,
    p: Palette,
) -> (String, egui::Color32) {
    use download_engine::torrent::RouterStatus;
    if !running {
        return (tr("Set up when the next torrent starts.").into(), p.muted);
    }
    match status {
        None | Some(RouterStatus::Looking) => (tr("Looking for your router…").into(), p.blue),
        Some(RouterStatus::Working { gateway, port }) => (
            tf!("Router {gateway} forwards port {port} to this computer. Renewed every 30 minutes.", gateway = gateway, port = port),
            p.accent,
        ),
        Some(RouterStatus::NoRouter) => (
            tf!("No router answered. Turn on UPnP in your router, or forward port {port} yourself.", port = port),
            p.orange,
        ),
        Some(RouterStatus::Taken { port, other: Some(device) }) => (
            tf!("Port {port} is already forwarded to another device ({device}). Choose another port.", port = port, device = device),
            p.warning,
        ),
        Some(RouterStatus::Taken { port, other: None }) => (
            tf!("Port {port} is already forwarded to another device. Choose another port.", port = port),
            p.warning,
        ),
        Some(RouterStatus::PermanentOnly) => (
            tr("Your router only accepts permanent rules, which would stay open after the app closes. Nothing was changed.").into(),
            p.orange,
        ),
        Some(RouterStatus::Shared { external }) => (
            tf!("Your internet provider shares one public address between customers ({address}), so a router rule can't help. Nothing was changed.", address = external),
            p.orange,
        ),
        Some(RouterStatus::Refused) => (
            tr("Your router refused to forward the port. Nothing was changed.").into(),
            p.warning,
        ),
        Some(RouterStatus::Unavailable) => (
            tr("Router setup isn't available on this network or system.").into(),
            p.muted,
        ),
        Some(RouterStatus::Failed) => (tr("Your router didn't answer properly.").into(), p.warning),
    }
}

fn toggle(ui: &mut egui::Ui, p: Palette, title: &str, detail: &str, glyph: &str, value: &mut bool) {
    toggle_with(ui, p, title, (detail, p.muted), glyph, value);
}

fn toggle_with(
    ui: &mut egui::Ui,
    p: Palette,
    title: &str,
    detail: (&str, egui::Color32),
    glyph: &str,
    value: &mut bool,
) -> egui::Response {
    let response = row_with(ui, p, title, detail, glyph, "", 60.0);
    if response.clicked() {
        *value = !*value;
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *value, title)
    });
    let track = Rect::from_min_size(
        pos2(
            response.rect.right() - TRAILING - 34.0,
            response.rect.center().y - 9.0,
        ),
        vec2(34.0, 18.0),
    );
    ui.painter()
        .rect_filled(track, 9, if *value { p.accent } else { p.track });
    let x = if *value {
        track.right() - 9.0
    } else {
        track.left() + 9.0
    };
    ui.painter().circle_filled(
        pos2(x, track.center().y),
        6.5,
        if *value { p.accent_text } else { p.muted },
    );
    response
}

impl Summary {
    pub(super) fn load(store: &Store) -> Self {
        let proxy = store
            .proxy_settings()
            .map(|settings| tr(settings.mode.label()).to_owned())
            .map_err(|error| error.to_string());
        let antivirus = store
            .antivirus_settings()
            .map(|settings| {
                if settings.enabled {
                    tr(settings.provider.label()).to_owned()
                } else {
                    tr("Off").into()
                }
            })
            .map_err(|error| error.to_string());
        Self {
            loaded: true,
            proxy,
            antivirus,
        }
    }
}

impl Desktop {
    pub(super) fn refresh_settings_summary(&mut self) {
        self.background_io.need_settings = true;
        self.last_refresh = Instant::now() - Duration::from_secs(1);
        self.request_snapshot(false);
    }

    pub(super) fn preferences_category(
        &mut self,
        ui: &mut egui::Ui,
        p: Palette,
        state: &mut preferences_window::State,
    ) -> Option<preferences_window::Editor> {
        use preferences_window::{Category, Editor};
        if !self.settings_summary.loaded {
            self.refresh_settings_summary();
        }
        let mut editor = None;
        let theme_session = &mut state.session;
        ui.label(RichText::new(state.category.label()).size(17.0).strong());
        ui.add_space(8.0);
        let interface = &mut state.interface;
        match state.category {
            Category::Appearance => {
                section(
                    ui,
                    p,
                    tr("Personalize Download Engine and choose where files are saved."),
                    |ui| {
                        let choices = [
                            (Appearance::System, tr("System")),
                            (Appearance::Light, tr("Light")),
                            (Appearance::Dark, tr("Dark")),
                            (Appearance::Custom, tr("Custom")),
                        ];
                        let stroke = ui.visuals().widgets.inactive.bg_stroke.width;
                        let width = choices
                            .iter()
                            .map(|(_, label)| view::button_width(ui, label) - 2.0 * stroke)
                            .sum::<f32>()
                            + 2.0 * stroke
                            + ui.spacing().item_spacing.x * (choices.len() - 1) as f32;
                        let theme = row_with(
                            ui,
                            p,
                            tr("Theme"),
                            (
                                tr(if cfg!(windows) {
                                    "Follow Windows or pick a fixed theme."
                                } else {
                                    "Follow the system or pick a fixed theme."
                                }),
                                p.muted,
                            ),
                            "\u{e790}",
                            "",
                            width + TRAILING,
                        );
                        let mut themes = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(trailing_slot(theme.rect, width))
                                .layout(Layout::left_to_right(Align::Center)),
                        );
                        for (appearance, label) in choices {
                            themes.selectable_value(&mut interface.appearance, appearance, label);
                        }
                        if interface.appearance == Appearance::Custom {
                            egui::Frame::new().inner_margin(12).show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                self.theme_assets.gallery(
                                    ui,
                                    &mut interface.custom_theme,
                                    theme_session,
                                    &self.store.paths.data,
                                    &mut self.folder_picker,
                                    &self.store.paths.downloads,
                                );
                            });
                        }
                        let language = row(
                            ui,
                            p,
                            tr("Language"),
                            tr("Choose the display language. Save to apply."),
                            "\u{e774}",
                            "",
                        );
                        ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(trailing_slot(language.rect, 180.0))
                                .layout(Layout::right_to_left(Align::Center)),
                        )
                        .horizontal(|ui| {
                            egui::ComboBox::from_id_salt("display-language")
                                .width(180.0)
                                .selected_text(interface.language.native_name())
                                .show_ui(ui, |ui| {
                                    for language in download_engine::i18n::Language::ALL {
                                        ui.selectable_value(
                                            &mut interface.language,
                                            language,
                                            language.native_name(),
                                        );
                                    }
                                });
                        });
                        toggle(
                            ui,
                            p,
                            tr("Compact rows"),
                            tr("Fit more downloads on screen."),
                            "\u{e8fd}",
                            &mut interface.compact_rows,
                        );
                        toggle(
                            ui,
                            p,
                            tr("Details panel"),
                            tr("Show the inspector when a download is selected."),
                            "\u{e8a0}",
                            &mut interface.show_details,
                        );
                        toggle(
                            ui,
                            p,
                            tr("Sidebar labels"),
                            tr("Show names next to sidebar icons."),
                            "app",
                            &mut interface.sidebar_labels,
                        );
                        let shown = 2 + interface.columns.iter().filter(|shown| **shown).count();
                        if navigation(
                            ui,
                            p,
                            tr("Table columns"),
                            tr("Choose, reorder and resize list columns."),
                            "\u{e8a0}",
                            &tf!("{shown} of 9 shown", shown = shown),
                        )
                        .clicked()
                        {
                            editor = Some(Editor::Columns);
                        }
                    },
                );
            }
            Category::Downloads => {
                section(ui, p, tr("DOWNLOADS"), |ui| {
                    toggle(
                        ui,
                        p,
                        tr("Download status window"),
                        tr("Show progress when you start a single download."),
                        "\u{e9d9}",
                        &mut interface.auto_download_status,
                    );
                    let path = self.store.paths.downloads.to_string_lossy().into_owned();
                    if navigation(ui, p, tr("Download folders"), tr("Sort new files into folders by type. Existing files stay where they are."), "folder", &path).clicked() { editor = Some(Editor::Folders); }
                    let speed = self
                        .limits
                        .global
                        .map(speed_limit_label)
                        .unwrap_or_else(|| tr("No limit").into());
                    if navigation(
                        ui,
                        p,
                        tr("Speed limits"),
                        tr("Cap the total speed or a single file."),
                        "\u{e9d9}",
                        &speed,
                    )
                    .clicked()
                    {
                        editor = Some(Editor::Speed);
                    }
                    let quota = if self.quota_status.blocked() {
                        tr("Limit reached")
                    } else if self.quota_status.limits.enabled() {
                        tr("On")
                    } else {
                        tr("Off")
                    };
                    if navigation(
                        ui,
                        p,
                        tr("Data quotas"),
                        tr("Hourly and daily data allowances."),
                        "\u{e9d9}",
                        quota,
                    )
                    .clicked()
                    {
                        editor = Some(Editor::Quotas);
                    }
                });
            }
            Category::Torrents => {
                // Only read here: nothing in Preferences starts the helper or asks a router.
                let (router, helper_running) = (
                    self.store.torrents.router_status(),
                    self.store.torrents.is_running(),
                );
                // A reviewed sample of a working router, for screenshots only.
                #[cfg(feature = "screenshot")]
                let (router, helper_running) = if std::env::var("IDM_EX_TEST_FEATURE").as_deref()
                    == Ok("torrent-router-working")
                {
                    let gateway = std::net::Ipv4Addr::new(192, 168, 1, 1);
                    let working = download_engine::torrent::RouterStatus::Working {
                        gateway,
                        port: 6881,
                    };
                    (Some(working), true)
                } else {
                    (router, helper_running)
                };
                let torrents = &mut state.torrents;
                section(ui, p, tr("TORRENTS"), |ui| {
                    toggle(
                        ui,
                        p,
                        tr("Torrent downloads"),
                        if torrents.enabled {
                            tr("On. A helper runs only while a torrent needs it.")
                        } else {
                            tr("Off. Nothing connects to other people.")
                        },
                        "\u{e716}",
                        &mut torrents.enabled,
                    );
                });
                if !torrents.enabled {
                    ui.label(
                        RichText::new(tr("Turn on torrents to change these."))
                            .small()
                            .color(p.muted),
                    );
                    ui.add_space(8.0);
                }
                // Rules can be prepared before torrents, incoming connections or uploading are enabled.
                section(ui, p, tr("PEER BLOCKING"), |ui| {
                    egui::Frame::new().inner_margin(12).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 5.0;
                        ui.label(tr("Blocked peers cannot download from you or send you pieces. Saving disconnects matching peers."));
                        ui.label(RichText::new(tr("IP addresses and networks")).strong());
                        ui.add(egui::TextEdit::multiline(&mut torrents.peer_filter.addresses)
                            .id_salt("torrent-blocked-addresses").desired_rows(2).desired_width(f32::INFINITY)
                            .char_limit(de_torrent::peer_filter::MAX_ADDRESS_TEXT)
                            .hint_text("192.0.2.7, 2001:db8::/32, 198.51.100.1-198.51.100.20"));
                        if peer_csv_picker(ui, &mut self.folder_picker, &self.store.paths.downloads,
                            tr("Choose IP blocklist CSV…"), &mut torrents.peer_filter.ip_csv, &mut state.error) {
                            state.reload_peer_filter = true;
                        }
                        ui.label(RichText::new(tr("Blocked countries")).strong());
                        ui.add(egui::TextEdit::singleline(&mut torrents.peer_filter.countries)
                            .id_salt("torrent-blocked-countries").desired_width(f32::INFINITY)
                            .char_limit(1024).hint_text(tr("Two-letter codes, for example MY, US")));
                        if peer_csv_picker(ui, &mut self.folder_picker, &self.store.paths.downloads,
                            tr("Choose country CSV…"), &mut torrents.peer_filter.country_csv, &mut state.error) {
                            state.reload_peer_filter = true;
                        }
                        ui.label(RichText::new(tr("Country rules use an extracted DB-IP Country Lite CSV. IP matching stays on this device.")).small().color(p.muted));
                    });
                });
                ui.add_enabled_ui(torrents.enabled, |ui| {
                    section(ui, p, tr("UPLOADING"), |ui| {
                        toggle(
                            ui,
                            p,
                            tr("Upload while downloading"),
                            tr("Helps other people. Some may send you less if this is off."),
                            "\u{e898}",
                            &mut torrents.upload,
                        );
                        ui.add_enabled_ui(torrents.upload, |ui| {
                            toggle(ui, p, tr("Seed completed torrents"),
                                tr("Continue sharing verified files after downloading. Up to four at once."),
                                "\u{e898}", &mut torrents.seed_completed);
                        });
                        ui.add_enabled_ui(torrents.upload && torrents.seed_completed, |ui| {
                            let ratio = row(ui, p, tr("Stop sharing at ratio"),
                                tr("Uploaded ÷ size of the chosen files."), "\u{e898}", "");
                            ui.new_child(egui::UiBuilder::new()
                                .max_rect(trailing_slot(ratio.rect, 130.0))
                                .layout(Layout::right_to_left(Align::Center)))
                                .horizontal(|ui| {
                                    egui::ComboBox::from_id_salt("torrent-share-ratio")
                                        .width(130.0)
                                        .selected_text(share_ratio_choice(torrents.share_ratio))
                                        .show_ui(ui, |ui| {
                                            for choice in std::iter::once(None)
                                                .chain(download_engine::torrent::limits::RATIOS.map(Some))
                                            {
                                                ui.selectable_value(&mut torrents.share_ratio,
                                                    choice, share_ratio_choice(choice));
                                            }
                                        });
                                });
                            let time = row(ui, p, tr("Stop sharing after"),
                                tr("Counts only time spent sharing."), "\u{e823}", "");
                            ui.new_child(egui::UiBuilder::new()
                                .max_rect(trailing_slot(time.rect, 130.0))
                                .layout(Layout::right_to_left(Align::Center)))
                                .horizontal(|ui| {
                                    egui::ComboBox::from_id_salt("torrent-share-time")
                                        .width(130.0)
                                        .selected_text(sharing_time_choice(torrents.share_seconds))
                                        .show_ui(ui, |ui| {
                                            for choice in std::iter::once(None)
                                                .chain(download_engine::torrent::limits::TIMES.map(Some))
                                            {
                                                ui.selectable_value(&mut torrents.share_seconds,
                                                    choice, sharing_time_choice(choice));
                                            }
                                        });
                                });
                            ui.horizontal(|ui| {
                                ui.add_space(54.0);
                                ui.label(RichText::new(tr("Sharing stops at whichever limit comes first. Files are never deleted.")).size(11.0).color(p.muted));
                            });
                            ui.add_space(8.0);
                        });
                        let limit = row(
                            ui,
                            p,
                            tr("Upload speed limit"),
                            tr("Applies to all torrents."),
                            "\u{e9d9}",
                            "",
                        );
                        ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(trailing_slot(limit.rect, 130.0))
                                .layout(Layout::right_to_left(Align::Center)),
                        )
                        .horizontal(|ui| {
                            let label = |rate: Option<u32>| {
                                rate.map_or_else(
                                    || tr("No limit").to_owned(),
                                    |rate| speed_limit_label(u64::from(rate)),
                                )
                            };
                            egui::ComboBox::from_id_salt("torrent-upload-limit")
                                .width(130.0)
                                .selected_text(label(torrents.upload_limit))
                                .show_ui(ui, |ui| {
                                    for rate in [None, Some(64), Some(256), Some(1024), Some(5120)]
                                    {
                                        let rate = rate.map(|kib: u32| kib * 1024);
                                        ui.selectable_value(
                                            &mut torrents.upload_limit,
                                            rate,
                                            label(rate),
                                        );
                                    }
                                });
                        });
                    });
                    section(ui, p, tr("TRANSFERS"), |ui| {
                        use de_torrent::mse::Encryption;
                        let encryption = row(
                            ui, p, tr("Peer encryption"),
                            tr("Legacy MSE obfuscation. Does not hide your IP address."),
                            "\u{e72e}", "",
                        );
                        #[cfg(feature = "screenshot")]
                        if std::env::var("IDM_EX_TEST_FEATURE")
                            .is_ok_and(|mode| mode.starts_with("torrent-transports"))
                        {
                            ui.scroll_to_rect(
                                encryption.rect.expand2(vec2(0.0, 90.0)), Some(Align::Center),
                            );
                        }
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(trailing_slot(encryption.rect, 140.0))
                                .layout(Layout::right_to_left(Align::Center)),
                            |ui| {
                                let label = |mode| match mode {
                                    Encryption::Disabled => tr("Off"),
                                    Encryption::Prefer => tr("Prefer encryption"),
                                    Encryption::Required => tr("Require encryption"),
                                };
                                egui::ComboBox::from_id_salt("torrent-encryption")
                                    .width(140.0)
                                    .selected_text(label(torrents.encryption))
                                    .show_ui(ui, |ui| {
                                        for mode in [Encryption::Disabled, Encryption::Prefer, Encryption::Required] {
                                            ui.selectable_value(&mut torrents.encryption, mode, label(mode));
                                        }
                                    });
                            },
                        );
                        toggle(ui, p, tr("Allow uTP connections"),
                            tr("Try UDP peers when TCP fails. Uses CUBIC congestion control."),
                            "\u{e716}", &mut torrents.utp);
                        toggle(ui, p, tr("Use web seeds"),
                            tr("Fetch and verify pieces from HTTP/HTTPS sources listed in the torrent."),
                            "\u{e774}", &mut torrents.web_seeds);
                    });
                    section(ui, p, tr("TORRENT NETWORK"), |ui| {
                        egui::Frame::new().inner_margin(12).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 6.0;
                        let heading = ui.label(RichText::new(tr("VPN / network interface")).strong());
                        #[cfg(feature = "screenshot")]
                        if std::env::var("IDM_EX_TEST_FEATURE").is_ok_and(|mode| mode.starts_with("torrent-binding")) {
                            ui.scroll_to_rect(heading.rect, Some(Align::TOP));
                        }
                        let _ = heading;
                        ui.label(RichText::new(tr("Bind torrents to one interface address. Transfers stop if it disappears; other downloads keep their own settings.")).small().color(p.muted));
                        let selected = torrents.binding.as_ref().map(|binding| {
                            let label = state.network_interfaces.as_ref().ok().and_then(|items| items.iter().find(|item| item.name == binding.interface)).map_or(binding.interface.as_str(), |item| item.label.as_str());
                            format!("{label} · {}", binding.address)
                        }).unwrap_or_else(|| tr("System routing (not bound)").to_owned());
                        egui::ComboBox::from_id_salt("torrent-interface")
                            .width(ui.available_width().min(480.0))
                            .selected_text(selected)
                            .show_ui(ui, |ui| {
                                if ui.selectable_label(torrents.binding.is_none(), tr("System routing (not bound)")).clicked() { torrents.binding = None; }
                                if let Ok(items) = &state.network_interfaces {
                                    for item in items.iter().filter(|item| item.up) {
                                        for address in &item.addresses {
                                            let selected = torrents.binding.as_ref().is_some_and(|binding| binding.interface == item.name && binding.address == *address);
                                            if ui.selectable_label(selected, format!("{} · {address}", item.label)).clicked() {
                                                torrents.binding = Some(de_torrent::network::Binding {
                                                    interface: item.name.clone(), address: *address,
                                                    dns: state.binding_dns.trim().parse().unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED)),
                                                });
                                                torrents.upnp = false;
                                            }
                                        }
                                    }
                                }
                            });
                        if ui.button(tr("Refresh interfaces")).clicked() {
                            state.network_interfaces = de_torrent::network::interfaces().map_err(|error| error.to_string());
                        }
                        if let Err(error) = &state.network_interfaces { ui.label(RichText::new(error).color(p.warning)); }
                        if let Some(binding) = &torrents.binding {
                            let available = state.network_interfaces.as_ref().is_ok_and(|items| items.iter().any(|item| item.name == binding.interface && item.up && item.addresses.contains(&binding.address)));
                            if !available { ui.label(RichText::new(tr("Selected interface address is unavailable. Torrents will stay blocked.")).color(p.warning)); }
                            ui.label(tr("DNS server IP"));
                            ui.add(egui::TextEdit::singleline(&mut state.binding_dns).desired_width(ui.available_width().min(480.0)).hint_text(tr("Enter the DNS server IP supplied by your VPN or network.")));
                            ui.label(RichText::new(tr("DNS uses this interface too. Use the same IP version as the selected address. Router port mapping is disabled while bound.")).small().color(p.muted));
                        }
                        });
                    });
                    section(ui, p, tr("FINDING PEERS"), |ui| {
                        let mut incoming = torrents.incoming_port.is_some();
                        let detail = if torrents.upnp {
                            tr("Let peers connect to this app. Firewall rules are not changed.")
                        } else {
                            tr("Let peers connect to this app. Router and firewall rules are not changed.")
                        };
                        toggle(ui, p, tr("Allow incoming connections"), detail, "\u{e716}", &mut incoming);
                        if incoming && torrents.incoming_port.is_none() {
                            state.network_warning = Some(preferences_window::TorrentNetworkWarning::Incoming);
                        }
                        // Turning the port off turns router setup off too, so turning the
                        // port on later never brings router setup back by itself.
                        if !incoming {
                            torrents.incoming_port = None;
                            torrents.upnp = false;
                        }
                        if let Some(port) = &mut torrents.incoming_port {
                            let port_label = if torrents.utp { tr("Incoming TCP / UDP port") } else { tr("Incoming TCP port") };
                            let port_row = row(ui, p, port_label, "1024–65535", "\u{e716}", "");
                            ui.new_child(egui::UiBuilder::new()
                                .max_rect(trailing_slot(port_row.rect, 130.0))
                                .layout(Layout::right_to_left(Align::Center)))
                                .add_sized(vec2(130.0, 28.0), egui::DragValue::new(port).range(1024..=65535).speed(1));
                            #[cfg(feature = "screenshot")]
                            if std::env::var("IDM_EX_TEST_FEATURE").is_ok_and(|mode| {
                                matches!(mode.as_str(), "torrent-sharing-network" | "torrent-router-preferences" | "torrent-router-working")
                            }) {
                                ui.scroll_to_rect(port_row.rect, Some(Align::Center));
                            }
                        }
                        ui.add_enabled_ui(torrents.incoming_port.is_some() && torrents.binding.is_none(), |ui| {
                            let mut upnp = torrents.upnp;
                            toggle(ui, p, tr("Set up my router (UPnP)"),
                                tr("Asks your router to forward this port while torrents run, then removes it."),
                                "\u{e839}", &mut upnp);
                            if upnp && !torrents.upnp {
                                state.network_warning = Some(preferences_window::TorrentNetworkWarning::Upnp);
                            } else if !upnp {
                                torrents.upnp = false;
                            }
                        });
                        if let (Some(port), true) = (torrents.incoming_port, torrents.upnp) {
                            let (text, color) = router_line(router, helper_running, port, p);
                            ui.horizontal_wrapped(|ui| {
                                ui.add_space(54.0);
                                ui.label(RichText::new(text).size(11.0).color(color));
                            });
                            ui.add_space(8.0);
                        }
                        toggle(
                            ui,
                            p,
                            tr("Find peers without a tracker (DHT)"),
                            tr("Uses DHT only after metadata confirms a public torrent."),
                            "\u{e716}",
                            &mut torrents.dht,
                        );
                    });
                });
                self.torrent_windows_setup(ui, p);
            }
            Category::Connection => {
                section(ui, p, tr("Connection"), |ui| {
                    let proxy = &self.settings_summary.proxy;
                    let response = navigation(
                        ui,
                        p,
                        tr("Proxy"),
                        tr("Proxy used for HTTP and HTTPS downloads."),
                        "\u{e71b}",
                        proxy.as_deref().unwrap_or(tr("Unavailable")),
                    );
                    if let Err(error) = proxy {
                        response.clone().on_hover_text(error);
                    }
                    if response.clicked() {
                        editor = Some(Editor::Proxy);
                    }
                    if navigation(
                        ui,
                        p,
                        tr("Download connections"),
                        tr("Set connections per file and website overrides."),
                        "\u{e968}",
                        tr("Configure"),
                    )
                    .clicked()
                    {
                        editor = Some(Editor::Connections);
                    }
                });
            }
            Category::Browser => {
                section(ui, p, tr("Browser & AI"), |ui| {
                    if navigation(
                        ui,
                        p,
                        tr("Browser integration"),
                        tr("Send links and downloads from Chrome, Edge, Brave and Firefox."),
                        "\u{e774}",
                        tr("Set up browsers"),
                    )
                    .clicked()
                    {
                        editor = Some(Editor::Browsers);
                    }
                    toggle(
                        ui,
                        p,
                        tr("Use browser session for TikTok"),
                        tr("You can change this for each download."),
                        "\u{e714}",
                        &mut interface.tiktok_browser_session,
                    );
                    #[cfg(windows)]
                    toggle(
                        ui,
                        p,
                        tr("Clipboard links"),
                        tr("Offer to download file links you copy in other apps."),
                        "\u{e77f}",
                        &mut interface.clipboard_links,
                    );
                    if navigation(
                        ui,
                        p,
                        tr("AI connection (MCP)"),
                        tr("Connect an AI client on this computer."),
                        "\u{e839}",
                        self.mcp.label(),
                    )
                    .clicked()
                    {
                        editor = Some(Editor::Mcp);
                    }
                });
            }
            Category::Antivirus => {
                section(ui, p, tr("Antivirus"), |ui| {
                    let antivirus = &self.settings_summary.antivirus;
                    let response = navigation(
                        ui,
                        p,
                        tr("Antivirus scan"),
                        tr("Scan finished files with your selected scanner."),
                        "\u{e83d}",
                        antivirus.as_deref().unwrap_or(tr("Unavailable")),
                    );
                    if let Err(error) = antivirus {
                        response.clone().on_hover_text(error);
                    }
                    if response.clicked() {
                        editor = Some(Editor::Antivirus);
                    }
                });
            }
            Category::Startup => self.preferences_startup(ui, p, state),
        }
        editor
    }

    fn preferences_startup(
        &mut self,
        ui: &mut egui::Ui,
        p: Palette,
        state: &mut preferences_window::State,
    ) {
        #[cfg(not(windows))]
        {
            section(ui, p, tr("Updates"), |ui| {
                toggle(
                    ui,
                    p,
                    tr("Check for updates on launch"),
                    tr("Check GitHub when Download Engine opens. You choose whether to update."),
                    "\u{e895}",
                    &mut state.interface.check_updates_on_launch,
                );
            });
        }
        #[cfg(windows)]
        {
            use crate::startup::State;
            self.startup.refresh_if_stale();
            let available = self.startup.state().is_ok();
            let detail = match self.startup.state() {
                Ok(State::OtherCopy(_)) => tr(
                    "Another Download Engine copy starts with Windows. Turn on to use this copy.",
                ),
                Ok(State::Missing(_)) => tr(
                    "Download Engine is set to start a missing program. Turn on to use this copy.",
                ),
                Ok(State::Blocked) if download_engine::windows_package::is_packaged() => {
                    tr("Enable Download Engine in Windows Settings > Apps > Startup.")
                }
                Ok(State::Blocked) => tr("Turned off in Task Manager. Turn on to allow it again."),
                Ok(State::On | State::Off) => {
                    tr("Open Download Engine when you sign in to Windows.")
                }
                Err(error) => error,
            };
            section(ui, p, tr("STARTUP"), |ui| {
                ui.add_enabled_ui(available, |ui| {
                    toggle(
                        ui,
                        p,
                        tr("Start with Windows"),
                        detail,
                        "\u{e7e8}",
                        &mut state.startup,
                    );
                });
                ui.add_enabled_ui(available && state.startup, |ui| {
                    toggle(
                        ui,
                        p,
                        tr("Start in the tray"),
                        tr("Stay hidden in the notification area until you open it."),
                        "\u{e921}",
                        &mut state.start_hidden,
                    );
                });
            });
            section(ui, p, tr("Tray & notifications"), |ui| {
                if download_engine::windows_package::is_packaged() {
                    ui.label(tr("Microsoft Store manages updates for this installation."));
                } else {
                    toggle(
                        ui,
                        p,
                        tr("Check for updates on launch"),
                        tr(
                            "Check GitHub when Download Engine opens. You choose whether to update.",
                        ),
                        "\u{e895}",
                        &mut state.interface.check_updates_on_launch,
                    );
                }
                ui.add_enabled_ui(
                    self.tray_available() || state.behavior.close_to_tray,
                    |ui| {
                        toggle(
                            ui,
                            p,
                            tr("Close window to the tray"),
                            tr("Window behavior"),
                            "\u{e7ed}",
                            &mut state.behavior.close_to_tray,
                        );
                    },
                );
                if !self.tray_available() {
                    ui.label(
                        RichText::new(tr(
                            "The tray is currently unavailable; closing will exit safely.",
                        ))
                        .small()
                        .color(p.muted),
                    );
                }
                toggle(
                    ui,
                    p,
                    tr("Notify when a download finishes"),
                    "",
                    "\u{e7ed}",
                    &mut state.behavior.notify_complete,
                );
                toggle(
                    ui,
                    p,
                    tr("Notify when a download needs attention"),
                    "",
                    "\u{e7ed}",
                    &mut state.behavior.notify_failed,
                );
                toggle(
                    ui,
                    p,
                    tr("Show notifications from scripts"),
                    "",
                    "\u{e7ed}",
                    &mut state.behavior.notify_scripts,
                );
                toggle(
                    ui,
                    p,
                    tr("Play a sound when downloads finish"),
                    "",
                    "\u{e767}",
                    &mut state.interface.completion_sound,
                );
            });
        }
    }
}
