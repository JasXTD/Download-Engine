//! Browser registration and connection instructions.
use super::*;
use download_engine::browser_setup::{DetectedExtension, ExtensionSource};
use std::path::Path;

#[derive(Default)]
pub(super) struct ExtensionDetection {
    scan: Option<checksums::Reader<Vec<DetectedExtension>>>,
    found: Vec<DetectedExtension>,
    selection: [Option<DetectedId>; 3],
}

enum DetectedId {
    Suggested(String),
    Chosen(String),
}

fn extension_label(found: &DetectedExtension) -> String {
    let source = match found.source {
        ExtensionSource::ChromeStore => "Chrome Web Store",
        ExtensionSource::EdgeStore => "Microsoft Edge Add-ons",
        ExtensionSource::Unpacked => tr("Unpacked extension"),
    };
    format!(
        "{source} {} · {} · {}",
        found.version,
        found.profile,
        &found.id[..8]
    )
}

impl Desktop {
    pub fn open_browser_setup(&mut self) {
        self.dialog = Some(Dialog::Browsers);
        self.refresh_browser_registration();
    }

    pub(super) fn refresh_browser_registration(&mut self) {
        self.browser_notice = None;
        #[cfg(windows)]
        if self.store_browser.is_some() {
            return;
        }
        let setup = BrowserSetup::discover();
        self.browser_expected = setup
            .as_ref()
            .ok()
            .and_then(|setup| setup.expected_extension_id(self.browser));
        self.browser_detection.scan = None;
        self.browser_detection.found.clear();
        let browser = self.browser;
        match setup.and_then(|setup| Ok((setup.status(browser)?, setup))) {
            Ok((status, setup)) => {
                self.browser_status = Some(status);
                if browser != Browser::Firefox {
                    match checksums::Reader::start(
                        self.background_io.context.clone(),
                        move |cancel| Ok(setup.detected_extensions(browser, &cancel)),
                    ) {
                        Ok(scan) => self.browser_detection.scan = Some(scan),
                        Err(error) => {
                            self.apply_detected_extensions(Vec::new());
                            self.browser_notice = Some((true, error.to_string()));
                        }
                    }
                }
            }
            Err(error) => {
                download_engine::diagnostics::error(
                    download_engine::diagnostics::Event::BrowserSetupFailed,
                    &error,
                );
                self.browser_status = None;
                self.browser_notice = Some((
                    true,
                    tf!("Cannot read registration: {error:#}", error = error),
                ));
            }
        }
    }

    pub(super) fn apply_detected_extensions(&mut self, found: Vec<DetectedExtension>) {
        let i = id_slot(self.browser);
        let id = &mut self.browser_ids[i];
        let selection = &mut self.browser_detection.selection[i];
        let update = match selection {
            Some(DetectedId::Chosen(previous)) if previous == id => {
                !found.iter().any(|e| e.id == *id)
            }
            Some(DetectedId::Suggested(previous)) => previous == id || id.is_empty(),
            _ => id.is_empty(),
        };
        if update {
            let next = match found.as_slice() {
                [one] => Some(&one.id),
                [] => self
                    .browser_expected
                    .as_ref()
                    .or(match &self.browser_status {
                        Some(RegistrationStatus::Registered { extension_id }) => Some(extension_id),
                        _ => None,
                    }),
                _ => None,
            };
            *id = next.cloned().unwrap_or_default();
            *selection = next.cloned().map(DetectedId::Suggested);
        }
        self.browser_detection.found = found;
    }

    fn detected_extension_picker(&mut self, ui: &mut egui::Ui) {
        ui.strong(tr("1. Installed extension"));
        let i = id_slot(self.browser);
        let found = &self.browser_detection.found;
        if let [one] = found.as_slice() {
            ui.label(extension_label(one))
                .on_hover_text(one.folder.display().to_string());
            return;
        }
        let selected = found
            .iter()
            .find(|e| e.id == self.browser_ids[i])
            .map(extension_label)
            .unwrap_or_else(|| tr("Choose an extension").into());
        egui::ComboBox::from_id_salt("detected-browser-extension")
            .selected_text(selected)
            .show_ui(ui, |ui| {
                for extension in found {
                    if ui
                        .selectable_label(
                            extension.id == self.browser_ids[i],
                            extension_label(extension),
                        )
                        .on_hover_text(extension.folder.display().to_string())
                        .clicked()
                    {
                        self.browser_ids[i] = extension.id.clone();
                        self.browser_detection.selection[i] =
                            Some(DetectedId::Chosen(extension.id.clone()));
                    }
                }
            });
    }

    pub(super) fn browser_dialog(&mut self, ctx: &egui::Context, p: Palette) {
        #[cfg(windows)]
        if self.store_browser.is_some() {
            self.store_browser_dialog(ctx, p);
            return;
        }
        if let Some(scan) = &self.browser_detection.scan {
            if let Some(result) = scan.poll() {
                self.browser_detection.scan = None;
                match result {
                    Ok(found) => self.apply_detected_extensions(found),
                    Err(error) => {
                        self.apply_detected_extensions(Vec::new());
                        self.browser_notice = Some((true, error.to_string()));
                    }
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }
        let mut close = false;
        let response = form_dialog::modal("browser-setup", p).show(ctx, |ui| {
            ui.set_width(540.0);
            close = form_dialog::title(
                ui,
                tr("Browser integration"),
                form_dialog::Icon::Symbol("\u{e774}"),
                p,
                true,
            );
            let previous = self.browser;
            ui.horizontal(|ui| {
                // The selector comes first so the description wraps in the space left of
                // it instead of running underneath it in longer languages.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::new()
                        .fill(p.background)
                        .stroke(egui::Stroke::new(1.0, p.border))
                        .corner_radius(6)
                        .inner_margin(egui::Margin::symmetric(4, 3))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for browser in Browser::ALL.into_iter().rev() {
                                ui.selectable_value(&mut self.browser, browser, browser.label());
                            }
                        });
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr(
                                    "Connect Chrome, Edge, Brave or Firefox in three quick steps.",
                                ))
                                .small()
                                .color(p.muted),
                            )
                            .wrap(),
                        );
                    });
                });
            });
            if previous != self.browser {
                self.refresh_browser_registration();
            }
            ui.add_space(6.0);
            let step_card = |ui: &mut egui::Ui, add_contents: &mut dyn FnMut(&mut egui::Ui)| {
                egui::Frame::new()
                    .fill(p.background)
                    .stroke(egui::Stroke::new(1.0, p.border))
                    .corner_radius(8)
                    .inner_margin(egui::Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 6.0;
                        add_contents(ui);
                    });
            };
            // Keep the scroll area sized to the viewport, not the previous modal height.
            let body_height = (ctx.content_rect().height() - 180.0).max(280.0);
            egui::ScrollArea::vertical()
                .min_scrolled_height(body_height)
                .max_height(body_height)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    step_card(ui, &mut |ui| {
                        let mut page = match self.browser {
                            Browser::Chrome => "chrome://extensions",
                            Browser::Edge => "edge://extensions",
                            Browser::Brave => "brave://extensions",
                            Browser::Firefox => "about:debugging#/runtime/this-firefox",
                        };
                        if self.browser_detection.found.is_empty() {
                            ui.strong("1. Load the extension");
                            // An immutable text buffer keeps the address selectable and copyable.
                            ui.add(
                                view::line_edit(&mut page)
                                    .id_salt("browser-extension-page")
                                    .font(egui::TextStyle::Monospace)
                                    .text_color(p.text)
                                    .desired_width(f32::INFINITY)
                                    .margin(egui::vec2(8.0, 4.0)),
                            );
                            ui.label(
                                RichText::new(if self.browser == Browser::Firefox {
                                    tr("Open the page above, click Load Temporary Add-on, and select manifest.json.")
                                } else {
                                    tr("Open the page above, enable Developer mode, and click Load unpacked.")
                                })
                                .small()
                                .color(p.muted),
                            );
                            if self.browser != Browser::Firefox {
                                ui.label(
                                    RichText::new(tr("This extension can only be used in Developer mode."))
                                        .small()
                                        .color(p.warning),
                                );
                            }
                        } else {
                            self.detected_extension_picker(ui);
                        }
                        ui.horizontal(|ui| {
                            if ui.button(tr("Copy extensions page")).clicked() {
                                ctx.copy_text(page.into());
                            }
                            if ui.button(tr("Open extension folder")).clicked() {
                                let result = BrowserSetup::discover().and_then(|setup| {
                                    let folder = setup.extension_folder(self.browser);
                                    anyhow::ensure!(
                                        folder.is_dir(),
                                        tr("Extension folder is missing. Use the packaged application")
                                    );
                                    download_engine::paths::open_folder(&folder)
                                });
                                if let Err(error) = result {
                                    self.browser_notice = Some((true, format!("{error:#}")));
                                }
                            }
                        });
                    });
                    step_card(ui, &mut |ui| {
                        let (badge, detail, tone) = match &self.browser_status {
                            Some(RegistrationStatus::Missing) => {
                                (tr("Not registered"), None, p.muted)
                            }
                            Some(RegistrationStatus::Registered { .. }) => {
                                (tr("Registered"), None, p.success)
                            }
                            Some(RegistrationStatus::OtherCopy { location }) => (
                                tr("Registered to another copy"),
                                Some(location.display().to_string()),
                                p.warning,
                            ),
                            Some(RegistrationStatus::NeedsRepair { message }) => (
                                tr("Needs repair"),
                                Some(message.clone()),
                                p.warning,
                            ),
                            None => (tr("Unavailable"), None, p.warning),
                        };
                        ui.horizontal(|ui| {
                            ui.strong("2. Connect to Download Engine");
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                egui::Frame::new()
                                    .fill(tone.gamma_multiply(0.14))
                                    .stroke(egui::Stroke::new(1.0, tone.gamma_multiply(0.35)))
                                    .corner_radius(255)
                                    .inner_margin(egui::Margin::symmetric(8, 2))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(badge).size(11.0).strong().color(tone));
                                    });
                            });
                        });
                        if self.browser != Browser::Firefox {
                            let index = id_slot(self.browser);
                            let edited = ui.add(
                                view::line_edit(&mut self.browser_ids[index])
                                    .hint_text(tr("Paste 32-letter extension ID from the extensions page"))
                                    .desired_width(f32::INFINITY)
                                    .char_limit(64),
                            ).changed();
                            if edited {
                                self.browser_detection.selection[index] = None;
                            }
                            if self.browser_detection.scan.is_some() {
                                ui.label(RichText::new(tr("Looking for the extension…")).small().color(p.muted));
                            } else if self.browser_detection.found.is_empty() && self.browser_expected.as_deref() == Some(self.browser_ids[index].as_str()) {
                                ui.label(
                                    RichText::new(tr("Filled in from this copy's extension folder. If you loaded the extension from another folder, paste the ID your browser shows."))
                                        .small()
                                        .color(p.muted),
                                );
                            }
                            if let Some(RegistrationStatus::Registered { extension_id }) = &self.browser_status
                                && self.browser.extension_id(&self.browser_ids[index]).is_ok()
                                && extension_id != self.browser_ids[index].trim()
                            {
                                ui.label(
                                    RichText::new(tf!(
                                        "Connected to a different extension ID ({id}). If your browser shows the ID above, click Connect browser to update it.",
                                        id = extension_id
                                    ))
                                    .small()
                                    .color(p.warning),
                                );
                            }
                        } else {
                            ui.label(
                                RichText::new(tr("Firefox uses a built-in extension ID."))
                                    .small()
                                    .color(p.muted),
                            );
                        }
                        if let Some(detail) = detail {
                            ui.label(RichText::new(detail).small().color(tone));
                        }
                        let other_copy = matches!(
                            self.browser_status,
                            Some(RegistrationStatus::OtherCopy { .. })
                        );
                        let own_copy = matches!(
                            self.browser_status,
                            Some(
                                RegistrationStatus::Registered { .. }
                                    | RegistrationStatus::NeedsRepair { .. }
                            )
                        );
                        ui.horizontal_wrapped(|ui| {
                            let ready = self.browser == Browser::Firefox || (self.browser_detection.scan.is_none()
                                && (self.browser_detection.found.len() < 2 || !self.browser_extension_id().is_empty()));
                            ui.add_enabled_ui(ready, |ui| if other_copy {
                                if form_dialog::primary_button(ui, tr("Switch to this copy")).clicked() {
                                    match self.browser.extension_id(self.browser_extension_id()) {
                                        Ok(_) => self.dialog = Some(Dialog::BrowserSwitch),
                                        Err(error) => self.browser_notice = Some((true, error.to_string())),
                                    }
                                }
                            } else if form_dialog::primary_button(ui, tr("Connect browser")).clicked() {
                                self.connect_browser(None);
                            });
                            if !other_copy && ui
                                .add_enabled(own_copy, egui::Button::new(tr("Disconnect")))
                                .clicked()
                            {
                                let result = BrowserSetup::discover()
                                    .and_then(|setup| setup.unregister(self.browser));
                                log_registration(
                                    &result,
                                    download_engine::diagnostics::Event::BrowserUnregistered,
                                );
                                if result.is_ok() { self.note_advanced_preferences_saved(); }
                                self.refresh_browser_registration();
                                self.browser_notice = Some(match result {
                                    Ok(_) => (
                                        false,
                                        tr("Browser registration removed.").into(),
                                    ),
                                    Err(error) => (true, format!("{error:#}")),
                                });
                            }
                            if ui.button(tr("Refresh status")).clicked() {
                                self.refresh_browser_registration();
                            }
                        });
                        if let Some((error, message)) = &self.browser_notice {
                            ui.label(
                                RichText::new(message)
                                    .small()
                                    .color(if *error { p.warning } else { p.success }),
                            );
                        }
                    });
                    step_card(ui, &mut |ui| {
                        ui.strong("3. Check the connection");
                        ui.label(
                            RichText::new(
                                tr("Open the extension popup and click Check connection to enable automatic capture."),
                            )
                            .small()
                            .color(p.muted),
                        );
                    });
                });
        });
        if close || response.should_close() {
            self.browser_detection.scan = None;
            self.dialog = None;
        }
    }

    fn browser_extension_id(&self) -> &str {
        if self.browser == Browser::Firefox {
            download_engine::browser_setup::FIREFOX_ID
        } else {
            self.browser_ids[id_slot(self.browser)].trim()
        }
    }

    fn connect_browser(&mut self, previous: Option<&Path>) {
        let id = self.browser_extension_id();
        let result = BrowserSetup::discover().and_then(|setup| match previous {
            Some(location) => setup.switch_from(self.browser, id, location),
            None => setup.register(self.browser, id),
        });
        log_registration(
            &result,
            download_engine::diagnostics::Event::BrowserRegistered,
        );
        if result.is_ok() {
            self.note_advanced_preferences_saved();
        }
        self.refresh_browser_registration();
        self.browser_notice = Some(match result {
            Ok(()) => (
                false,
                tr("Connected. Click Check connection in the extension popup.").into(),
            ),
            Err(error) => (true, format!("{error:#}")),
        });
    }

    pub(super) fn browser_switch_dialog(&mut self, ctx: &egui::Context, p: Palette) {
        // The setup form stays closed during confirmation, keeping the reviewed
        // browser, extension ID and location fixed until the user responds.
        let Some(RegistrationStatus::OtherCopy { location }) = &self.browser_status else {
            self.dialog = Some(Dialog::Browsers);
            return;
        };
        let mut confirm = false;
        let mut cancel = false;
        let response = form_dialog::modal("browser-switch", p).show(ctx, |ui| {
            cancel = form_dialog::header(
                ui,
                tr("Switch to this copy"),
                "",
                form_dialog::Icon::Symbol("\u{e774}"),
                p,
                true,
            );
            ui.label(tf!(
                "New downloads from {} will go to this copy.",
                self.browser.label()
            ));
            ui.add_space(4.0);
            ui.strong(tr("Current location"));
            ui.add(egui::Label::new(location.to_string_lossy()).wrap());
            if let Ok(executable) = std::env::current_exe() {
                ui.strong(tr("This copy"));
                ui.add(egui::Label::new(executable.to_string_lossy()).wrap());
            }
            ui.strong(tr("Extension ID"));
            ui.add(egui::Label::new(self.browser_extension_id()).wrap());
            form_dialog::controls(ui, |ui| {
                confirm = form_dialog::primary_button(ui, tr("Use this copy")).clicked();
                cancel |= form_dialog::secondary_button(ui, tr("Cancel")).clicked();
            });
        });
        if cancel || response.should_close() {
            self.dialog = Some(Dialog::Browsers);
        } else if confirm {
            let previous = location.clone();
            self.dialog = Some(Dialog::Browsers);
            self.connect_browser(Some(&previous));
        }
    }
}

#[cfg(windows)]
impl Desktop {
    fn store_browser_dialog(&mut self, ctx: &egui::Context, p: Palette) {
        let mut close = false;
        let response = form_dialog::modal("browser-setup", p).show(ctx, |ui| {
            ui.set_width(450.0);
            close = form_dialog::title(ui, tr("Browser integration"), form_dialog::Icon::Symbol("\u{e774}"), p, true);
            ui.label("Install the Download Engine extension for your browser.");
            ui.horizontal_wrapped(|ui| {
                ui.hyperlink_to("Chrome / Brave", "https://chromewebstore.google.com/detail/dedbmjfdofigmfigagjnjileiepfhnio");
                ui.hyperlink_to("Edge", "https://microsoftedge.microsoft.com/addons/detail/iajnaapofneomiabnmikpkafbikdbpil");
                ui.hyperlink_to("Firefox", "https://addons.mozilla.org/firefox/addon/download-engine-extension/");
            });
            ui.separator();
            ui.label(tr("In the extension, open Manage connection → Use the Microsoft Store app, paste the code and choose Pair browser."));
            if let Some(Ok(connection)) = &mut self.store_browser {
                let copy = ui.button("Copy pairing code").on_hover_text("Alt+C");
                if copy.clicked() || ui.input_mut(|input| input.consume_key(egui::Modifiers::ALT, egui::Key::C)) {
                    self.browser_notice = Some(match connection.invite().and_then(|code| copy_pairing_code(&code)) {
                        Ok(()) => (false, "Code copied. It works once and expires in five minutes.".into()),
                        Err(e) => (true,format!("{e:#}"))
                    });
                }
                ui.label(format!("Paired browsers: {}", connection.paired_count()));
                if ui.button("Disconnect all browsers").clicked() {
                    self.browser_notice = Some(match connection.disconnect() {
                        Ok(()) => (false, "Browser connections disconnected.".into()),
                        Err(e) => (true, format!("{e:#}"))
                    });
                }
            } else if let Some(Err(error)) = &self.store_browser {
                ui.colored_label(p.warning,error);
                if ui.button("Reset browser pairing").clicked() {
                    self.store_browser = Some(download_engine::store_browser::Connection::reset(self.store.clone()).map_err(|e|format!("{e:#}")));
                }
            }
            if let Some((error, notice))=&self.browser_notice { ui.colored_label(if *error {p.warning} else {p.success},notice); }
        });
        if close || response.should_close() {
            self.dialog = None;
        }
    }
}

#[cfg(windows)]
fn pairing_clipboard_options()
-> windows::core::Result<windows::ApplicationModel::DataTransfer::ClipboardContentOptions> {
    let options = windows::ApplicationModel::DataTransfer::ClipboardContentOptions::new()?;
    options.SetIsAllowedInHistory(false)?;
    options.SetIsRoamable(false)?;
    Ok(options)
}

#[cfg(windows)]
fn copy_pairing_code(code: &str) -> anyhow::Result<()> {
    use windows::ApplicationModel::DataTransfer::{Clipboard, DataPackage};
    let content = DataPackage::new()?;
    content.SetText(&windows::core::HSTRING::from(code))?;
    anyhow::ensure!(
        Clipboard::SetContentWithOptions(&content, &pairing_clipboard_options()?)?,
        "Windows could not copy the pairing code. Try again."
    );
    Ok(())
}

#[cfg(all(test, windows))]
#[test]
fn pairing_clipboard_excludes_history_and_roaming() {
    let options = pairing_clipboard_options().unwrap();
    assert!(!options.IsAllowedInHistory().unwrap());
    assert!(!options.IsRoamable().unwrap());
}

/// Each Chromium browser keeps its own extension ID draft; Firefox has a built-in ID.
fn id_slot(browser: Browser) -> usize {
    match browser {
        Browser::Edge => 1,
        Browser::Brave => 2,
        Browser::Chrome | Browser::Firefox => 0,
    }
}

fn log_registration<T>(result: &anyhow::Result<T>, event: download_engine::diagnostics::Event) {
    use download_engine::diagnostics::{self, Details, Event, Level};
    match result {
        Ok(_) => diagnostics::record(Level::Info, event, Details::default()),
        Err(error) => diagnostics::error(Event::BrowserSetupFailed, error),
    }
}
