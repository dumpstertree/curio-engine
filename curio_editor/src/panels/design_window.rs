//! The Designs window: the Figma and Penpot files the project is linked to, and the keys to read them.

use crate::design::{DesignService, DesignSource, DesignState};
use crate::icons::Icon;
use crate::panels::widgets;
use crate::state::EditorState;
use crate::theme;
use eframe::egui::{self, RichText, Ui};

const WIDTH: f32 = 560.0;

/// What a click asks for, done once nothing borrows the list.
enum Action {
    Fetch(String),
    Unlink(String),
}

pub fn show(ctx: &egui::Context, state: &mut EditorState) {
    if !state.design.window_open {
        return;
    }
    let mut action = None;
    let mut close = false;
    let frame = egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::ZERO);
    egui::Window::new("Designs")
        .title_bar(false)
        .resizable(false)
        .frame(frame)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .fixed_size(egui::vec2(WIDTH.min(ctx.screen_rect().width() - 24.0), 0.0))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            widgets::header(ui, true, |ui| {
                widgets::title(ui, "Designs");
                widgets::right(ui, |ui| close = widgets::icon_button(ui, Icon::Cross, "Close").clicked());
            });
            egui::ScrollArea::vertical()
                .max_height(ctx.screen_rect().height() * 0.75)
                // the window is only as high as what is in it, up to there
                .min_scrolled_height(ctx.screen_rect().height() * 0.75)
                .show(ui, |ui| {
                    ui.add_space(5.0);
                    let design = &mut state.design;
                    if let Some(error) = &design.read_error {
                        widgets::note(ui, &format!("design.links could not be read: {error}"), theme::RED);
                        return;
                    }
                    action = list(ui, design);
                    widgets::section(ui, Some(Icon::Plus), "Link a design", false, |_| {});
                    ui.add_enabled_ui(!design.is_fetching(), |ui| link_form(ui, design));
                    keys(ui, design);
                    if let Some(error) = &design.error {
                        widgets::note(ui, error, theme::RED);
                    }
                    ui.add_space(6.0);
                });
        });
    match action {
        Some(Action::Fetch(key)) => state.fetch_designs(Some(&key)),
        Some(Action::Unlink(key)) => state.unlink_design(&key),
        None => {}
    }
    if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) && ctx.memory(|m| m.focused().is_none()) {
        state.design.window_open = false;
        state.design.error = None;
        state.design.confirm_unlink = None;
    }
}

fn list(ui: &mut Ui, design: &mut DesignState) -> Option<Action> {
    let mut action = None;
    if design.sources.designs.is_empty() {
        widgets::note(ui, "Link a Figma or Penpot file, and its boards become compositions that a fetch keeps up to date.", theme::TEXT_MUTED);
    }
    for source in design.sources.designs.clone() {
        let key = source.key();
        widgets::row(ui, |ui| {
            widgets::icon(ui, Icon::Link, theme::CREAM);
            widgets::right(ui, |ui| {
                ui.add_enabled_ui(!design.is_fetching(), |ui| {
                    if widgets::small_icon_button(ui, Icon::Bin, "Unlink").clicked() {
                        design.confirm_unlink = Some(key.clone());
                    }
                    if widgets::small_icon_button(ui, Icon::Pull, "Fetch this design").clicked() {
                        action = Some(Action::Fetch(key.clone()));
                    }
                });
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| widgets::row_label(ui, source.title(), theme::TEXT_PRIMARY));
            });
        });
        let part = if source.part_only { ", one page or frame" } else { "" };
        widgets::note(ui, &format!("{}{part}, into {}", source.service().name(), source.folder), theme::TEXT_MUTED);
        if design.confirm_unlink.as_ref() == Some(&key) {
            widgets::note(ui, "Unlink it? Its compositions stay and can be edited, but are not updated any more.", theme::CREAM);
            widgets::row(ui, |ui| {
                if ui.button("Unlink").clicked() {
                    action = Some(Action::Unlink(key.clone()));
                }
                if ui.button("Keep").clicked() {
                    design.confirm_unlink = None;
                }
            });
        }
        outcome(ui, design, &source, &key);
        ui.add_space(6.0);
    }
    action
}

/// What the design's last fetch did, or is doing.
fn outcome(ui: &mut Ui, design: &mut DesignState, source: &DesignSource, key: &str) {
    if design.is_fetching_design(key) {
        widgets::note(ui, if design.progress.is_empty() { "Fetching" } else { &design.progress }, theme::ACCENT);
        return;
    }
    if design.keys.get(&source.host()).is_none() {
        widgets::note(ui, "There is no key for it on this machine. Add one below.", theme::CREAM);
        return;
    }
    let report = match design.results.get(key) {
        Some(Ok(report)) => report,
        Some(Err(e)) => {
            widgets::note(ui, e, theme::RED);
            return;
        }
        None => return,
    };
    widgets::note(ui, &report.summary(), theme::GREEN);
    if !report.gone.is_empty() {
        widgets::note(ui, &format!("No longer in the design, but kept: {}", report.gone.join(", ")), theme::CREAM);
    }
    if report.warnings.is_empty() {
        return;
    }
    let shown = design.opened.contains(key);
    let count = report.warnings.len();
    let text = format!("{} {count} {}", if shown { "Hide" } else { "Show" }, if count == 1 { "note" } else { "notes" });
    if shown {
        for warning in &report.warnings {
            widgets::note(ui, warning, theme::TEXT_SECONDARY);
        }
    }
    widgets::row(ui, |ui| {
        if ui.button(text).clicked() && !design.opened.remove(key) {
            design.opened.insert(key.to_string());
        }
    });
}

fn link_form(ui: &mut Ui, design: &mut DesignState) {
    widgets::field(ui, "address", theme::TEXT_SECONDARY, |ui| {
        text(ui, &mut design.url, "The file's address in the browser", false);
    });
    let source = DesignSource::new(&design.url, &design.folder, design.part_only);
    // the address alone decides what else is asked
    let known = DesignSource::new(&design.url, "assets", false).ok();
    if let Some(known) = &known {
        let host = known.host();
        if design.keys.get(&host).is_none() {
            key_field(ui, design, &host, known.service());
        }
        if known.part().is_some() {
            let what = match known.service() {
                DesignService::Figma => "only the page or frame in the address",
                DesignService::Penpot => "only the page in the address",
            };
            widgets::row(ui, |ui| {
                ui.checkbox(&mut design.part_only, what);
            });
        }
    }
    widgets::field(ui, "folder", theme::TEXT_SECONDARY, |ui| {
        text(ui, &mut design.folder, "assets/ui", false);
    });
    if let Err(e) = source.as_ref().map(|_| ()) {
        if !design.url.trim().is_empty() {
            widgets::note(ui, e, theme::CREAM);
        }
    }
    let has_key = known.is_some_and(|x| {
        let host = x.host();
        design.keys.get(&host).is_some()
            || design
                .typed_keys
                .get(&host)
                .is_some_and(|key| !key.trim().is_empty())
    });
    ui.add_space(3.0);
    widgets::row(ui, |ui| {
        if ui
            .add_enabled(source.is_ok() && has_key, egui::Button::new("Link and fetch"))
            .clicked()
        {
            design.error = None;
            design.add();
        }
    });
}

/// The keys on this machine, and the ones the project's designs still need.
fn keys(ui: &mut Ui, design: &mut DesignState) {
    let hosts = design.hosts();
    if hosts.is_empty() {
        return;
    }
    widgets::section(ui, None, "Keys", false, |_| {});
    for host in hosts {
        let service = if host == crate::figma::HOST { DesignService::Figma } else { DesignService::Penpot };
        if design.keys.get(&host).is_some() && !design.typed_keys.contains_key(&host) {
            widgets::row(ui, |ui| {
                widgets::right(ui, |ui| {
                    if ui.button("Forget").clicked() {
                        design.error = design.keys.set(&host, None).err();
                    }
                    if ui.button("Replace").clicked() {
                        design.typed_keys.insert(host.clone(), String::new());
                    }
                    ui.label(RichText::new("saved").color(theme::GREEN));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| widgets::row_label(ui, &host_name(&host, service), theme::TEXT_SECONDARY));
                });
            });
            continue;
        }
        // the form above asks for it already
        if design.keys.get(&host).is_none() && !design.sources.designs.iter().any(|x| x.host() == host) {
            continue;
        }
        key_field(ui, design, &host, service);
        widgets::row(ui, |ui| {
            if ui.button("Save key").clicked() {
                design.error = None;
                design.save_key(&host);
            }
            if design.keys.get(&host).is_some() && ui.button("Cancel").clicked() {
                design.typed_keys.remove(&host);
            }
        });
    }
    widgets::note(ui, "Keys are saved on this machine only, never in the project.", theme::TEXT_MUTED);
}

fn key_field(ui: &mut Ui, design: &mut DesignState, host: &str, service: DesignService) {
    widgets::field(ui, &format!("{} key", service.name()), theme::TEXT_SECONDARY, |ui| {
        text(ui, design.typed_keys.entry(host.to_string()).or_default(), "Access token", true);
    });
    let server = host.split_once("://").map_or(host, |(_, x)| x);
    let help = match service {
        DesignService::Figma => service.key_help().to_string(),
        DesignService::Penpot => format!("For {server}. {}", service.key_help()),
    };
    widgets::note(ui, &help, theme::TEXT_MUTED);
}

/// Penpot can run anywhere, so its server is named.
fn host_name(host: &str, service: DesignService) -> String {
    match service {
        DesignService::Figma => service.name().to_string(),
        DesignService::Penpot => format!("{} ({})", service.name(), host.split_once("://").map_or(host, |(_, x)| x)),
    }
}

fn text(ui: &mut Ui, value: &mut String, hint: &str, secret: bool) {
    ui.add(
        egui::TextEdit::singleline(value)
            .password(secret)
            .hint_text(RichText::new(hint).color(theme::TEXT_MUTED))
            .margin(egui::Margin::symmetric(4, 1))
            .desired_width(ui.available_width() - 8.0),
    );
}
