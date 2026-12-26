pub mod cover;
pub mod panels;
pub mod preview;
pub mod typeset;

use egui::{Align, Color32, FontId, Frame, Layout, Margin, RichText, Stroke, StrokeKind, Vec2};

use crate::app::{FolioFoldApp, WorkspaceMode};
use crate::cover_export::CoverExportKind;
use crate::theme;

pub fn workspace_bar(app: &mut FolioFoldApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        for workspace in WorkspaceMode::ALL {
            let selected = app.workspace == workspace;
            let label = match workspace {
                WorkspaceMode::TypesetStudio => "TYPESET STUDIO",
                WorkspaceMode::TextBlockImposition => "IMPOSITION",
                WorkspaceMode::CoverCaseStudio => "COVER & CASE STUDIO",
            };
            let button =
                egui::Button::new(RichText::new(label).strong().size(10.0).color(if selected {
                    theme::TEXT
                } else {
                    theme::MUTED
                }))
                .fill(if selected {
                    theme::ACCENT_DIM
                } else {
                    Color32::from_rgb(24, 32, 44)
                })
                .stroke(Stroke::new(
                    1.0,
                    if selected {
                        theme::ACCENT
                    } else {
                        theme::BORDER
                    },
                ))
                .corner_radius(7)
                .min_size(Vec2::new(184.0, 28.0));
            if ui.add(button).clicked() {
                app.set_workspace(workspace);
            }
        }
        ui.add_space(10.0);
        ui.label(
            RichText::new(match app.workspace {
                WorkspaceMode::TypesetStudio => {
                    "Manuscript · front matter · shaped text · signature-aware pagination"
                }
                WorkspaceMode::TextBlockImposition => {
                    "Signature imposition · duplex sheets · separate-signature PDFs"
                }
                WorkspaceMode::CoverCaseStudio => {
                    "Spine + board geometry · artwork · 1:1 template and print exports"
                }
            })
            .size(8.5)
            .color(theme::FAINT),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(6.0);
            badge(
                ui,
                match app.workspace {
                    WorkspaceMode::TypesetStudio => "LIVE VERSO / RECTO",
                    WorkspaceMode::TextBlockImposition => "DUPLEX SHEETS",
                    WorkspaceMode::CoverCaseStudio => "1:1 MM GUIDE",
                },
                Color32::from_rgb(24, 34, 44),
                theme::ACCENT,
            );
        });
    });
}

pub fn left_panel(app: &mut FolioFoldApp, ui: &mut egui::Ui) {
    match app.workspace {
        WorkspaceMode::TypesetStudio => typeset::left_panel(app, ui),
        WorkspaceMode::TextBlockImposition => panels::left_panel(app, ui),
        WorkspaceMode::CoverCaseStudio => cover::left_panel(app, ui),
    }
}

pub fn right_panel(app: &mut FolioFoldApp, ui: &mut egui::Ui) {
    match app.workspace {
        WorkspaceMode::TypesetStudio => typeset::right_panel(app, ui),
        WorkspaceMode::TextBlockImposition => panels::right_panel(app, ui),
        WorkspaceMode::CoverCaseStudio => cover::right_panel(app, ui),
    }
}

pub fn preview_panel(app: &mut FolioFoldApp, ui: &mut egui::Ui) {
    match app.workspace {
        WorkspaceMode::TypesetStudio => typeset::preview_panel(app, ui),
        WorkspaceMode::TextBlockImposition => preview::preview_panel(app, ui),
        WorkspaceMode::CoverCaseStudio => cover::canvas(app, ui),
    }
}

pub fn header(app: &mut FolioFoldApp, ui: &mut egui::Ui) {
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add(
            egui::Image::new(&app.icon_texture)
                .fit_to_exact_size(Vec2::splat(36.0))
                .corner_radius(8),
        );

        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("FolioFold")
                        .strong()
                        .size(23.0)
                        .color(theme::TEXT),
                );
                version_pill(app, ui);
                badge(
                    ui,
                    "MIT LICENSE",
                    Color32::from_rgb(34, 45, 62),
                    theme::MUTED,
                );
            });
            ui.label(
                RichText::new(
                    "Book typesetting, PDF imposition, and cover engineering for binders",
                )
                .size(9.5)
                .color(theme::FAINT),
            );
        });

        ui.add_space(8.0);
        match app.workspace {
            WorkspaceMode::TypesetStudio => {
                header_stat(ui, "PAGES", &app.typeset.document.total_pages.to_string());
                header_stat(
                    ui,
                    "CHAPTERS",
                    &app.typeset.manuscript.chapters.len().to_string(),
                );
                header_stat(ui, "WORDS", &app.typeset.total_words().to_string());
            }
            WorkspaceMode::TextBlockImposition => {
                let pages = app
                    .source
                    .as_ref()
                    .map(|source| source.page_count())
                    .unwrap_or(0);
                header_stat(ui, "PAGES", &pages.to_string());
                header_stat(ui, "SHEETS", &app.plan.sheets.len().to_string());
                header_stat(ui, "BLANKS", &app.plan.blank_pages.to_string());
            }
            WorkspaceMode::CoverCaseStudio => {
                let settings = &app.cover.settings;
                if let Some((width, height, _)) = settings.measured_block_mm() {
                    header_stat(ui, "BLOCK", &format!("{width:.0} x {height:.0}"));
                } else {
                    header_stat(
                        ui,
                        "TRIM",
                        &format!(
                            "{:.0} x {:.0}",
                            settings.trim_width_mm, settings.trim_height_mm
                        ),
                    );
                }
                header_stat(
                    ui,
                    "SPINE",
                    &format!("{:.1} mm", settings.effective_spine_width_mm()),
                );
                header_stat(ui, "LEAVES", &settings.sheet_count.to_string());
            }
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let typeset_mode = app.workspace == WorkspaceMode::TypesetStudio;
            let cover_mode = app.workspace == WorkspaceMode::CoverCaseStudio;
            let cover_ready = cover_mode
                && app.cover.geometry().ok().is_some_and(|geometry| {
                    crate::cover_export::print_page_layout(&geometry, &app.cover.settings).is_ok()
                })
                && !app.cover.exporting
                && app.cover.loading_art.is_none()
                && !app.loading;
            let enabled = if typeset_mode {
                !app.typeset_exporting && !app.typeset_handoff_pending
            } else if cover_mode {
                cover_ready
            } else {
                app.can_export()
            };
            let export_text = if typeset_mode {
                if app.typeset_exporting {
                    "Writing interior…"
                } else {
                    "Export Interior PDF"
                }
            } else if cover_mode {
                if app.cover.exporting {
                    "Exporting…"
                } else {
                    "Export Cover PDF"
                }
            } else if app.exporting {
                "Exporting…"
            } else {
                "Export Imposed PDF"
            };
            let export_button = egui::Button::new(RichText::new(export_text).strong().size(12.0))
                .fill(if enabled {
                    theme::ACCENT_DIM
                } else {
                    Color32::from_rgb(28, 38, 48)
                })
                .min_size(Vec2::new(156.0, 32.0));
            if ui
                .add_enabled(enabled, export_button)
                .on_hover_text(if typeset_mode {
                    "Write the vector interior PDF with embedded book fonts."
                } else if cover_mode {
                    "Write the full-size print-ready cover PDF."
                } else {
                    "Write the imposed sheet sequence as a print-ready PDF."
                })
                .clicked()
            {
                if typeset_mode {
                    app.start_typeset_export_dialog();
                } else if cover_mode {
                    crate::ui::cover::export_dialog(app, CoverExportKind::PrintPdf);
                } else {
                    app.start_export();
                }
            }

            if !typeset_mode {
                let open = egui::Button::new(RichText::new("Open PDF").size(12.0))
                    .min_size(Vec2::new(94.0, 32.0));
                if ui
                    .add_enabled(!app.loading, open)
                    .on_hover_text(if cover_mode {
                        "Choose a PDF to sync trim, sheet count, and signatures."
                    } else {
                        "Choose a PDF to impose."
                    })
                    .clicked()
                {
                    app.open_pdf_dialog();
                }
            }

            ui.menu_button(RichText::new("Project").size(11.5), |ui| {
                if ui.button("New project").clicked() {
                    app.new_project();
                    ui.close();
                }
                if ui.button("Open project…").clicked() {
                    app.open_project_dialog();
                    ui.close();
                }
                if ui.button("Save project").clicked() {
                    app.save_project_dialog();
                    ui.close();
                }
                if ui.button("Save project as…").clicked() {
                    app.save_project_as();
                    ui.close();
                }
                ui.separator();
                ui.label(
                    RichText::new(if app.project_dirty {
                        "Unsaved changes"
                    } else if app.project_path.is_some() {
                        "Saved"
                    } else {
                        "No project file yet"
                    })
                    .size(8.5)
                    .color(if app.project_dirty {
                        theme::WARNING
                    } else {
                        theme::FAINT
                    }),
                );
            });

            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(77, 208, 200, 18))
                .corner_radius(8)
                .inner_margin(Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.painter().circle_filled(
                            ui.cursor().min + Vec2::new(4.0, 8.0),
                            3.0,
                            theme::ACCENT,
                        );
                        ui.add_space(9.0);
                        ui.label(
                            RichText::new("PURE RUST PDF")
                                .size(9.0)
                                .color(theme::ACCENT)
                                .strong(),
                        );
                    });
                });
        });
    });
}

fn version_pill(app: &mut FolioFoldApp, ui: &mut egui::Ui) {
    let response = ui.add(
        egui::Button::new(
            RichText::new(crate::version::version_badge())
                .size(8.5)
                .color(theme::ACCENT),
        )
        .fill(theme::ACCENT_DIM)
        .stroke(Stroke::new(1.0, Color32::from_rgb(30, 104, 105)))
        .corner_radius(6)
        .min_size(Vec2::new(0.0, 18.0)),
    );
    let response = response.on_hover_ui(|ui| {
        ui.label(
            RichText::new(crate::version::version_line())
                .strong()
                .size(10.0)
                .color(theme::TEXT),
        );
        ui.label(
            RichText::new(app.codename_quote())
                .size(9.0)
                .color(theme::MUTED),
        );
        ui.label(
            RichText::new("Click to cycle release notes.")
                .size(8.0)
                .color(theme::FAINT),
        );
    });
    if response.clicked() {
        app.cycle_codename_quote();
    }
}

fn header_stat(ui: &mut egui::Ui, label: &str, value: &str) {
    Frame::new()
        .fill(Color32::from_rgb(17, 24, 35))
        .corner_radius(7)
        .inner_margin(Margin::symmetric(8, 3))
        .stroke(Stroke::new(1.0, theme::BORDER_FAINT))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(label).size(7.5).color(theme::FAINT));
                ui.label(RichText::new(value).size(12.0).color(theme::TEXT).strong());
            });
        });
}

pub fn status_bar(app: &mut FolioFoldApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.add_space(3.0);
        if app.loading
            || app.exporting
            || app.exporting_signatures
            || app.typeset_exporting
            || app.typeset.is_repaginating()
            || app.cover.is_busy()
        {
            ui.add(egui::Spinner::new().size(12.0).color(theme::ACCENT));
        } else {
            ui.painter().circle_filled(
                ui.cursor().min + Vec2::new(3.0, 10.0),
                3.5,
                status_color(app),
            );
            ui.add_space(10.0);
        }
        ui.label(RichText::new(&app.status).size(9.5).color(theme::MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if app.workspace == WorkspaceMode::TypesetStudio {
                let studio = &app.typeset;
                ui.label(
                    RichText::new(format!(
                        "{} pages · {} signatures · {:.0} × {:.0} mm · {:.1}/{:.1} pt",
                        studio.document.total_pages,
                        studio.document.signature_count(),
                        studio.document.trim_width_mm,
                        studio.document.trim_height_mm,
                        studio.settings.font_size_pt,
                        studio.settings.line_height_pt()
                    ))
                    .size(8.5)
                    .color(theme::FAINT),
                );
                if studio.controller.is_dirty() {
                    ui.separator();
                    ui.label(
                        RichText::new("SETTING TYPE…")
                            .size(8.0)
                            .color(theme::WARNING),
                    );
                }
            } else if app.workspace == WorkspaceMode::CoverCaseStudio {
                let settings = &app.cover.settings;
                let summary = if let Some((width, height, spine)) = settings.measured_block_mm() {
                    format!(
                        "{} · measured {:.1} x {:.1} x {:.2} mm · adjusted spine {:.2} mm · {} leaves",
                        settings.style.short_label(),
                        width,
                        height,
                        spine,
                        settings.effective_spine_width_mm(),
                        settings.sheet_count
                    )
                } else {
                    format!(
                        "{} · trim {:.1} x {:.1} mm · spine {:.2} mm · {} leaves",
                        settings.style.short_label(),
                        settings.trim_width_mm,
                        settings.trim_height_mm,
                        settings.effective_spine_width_mm(),
                        settings.sheet_count
                    )
                };
                ui.label(RichText::new(summary).size(8.5).color(theme::FAINT));
                if app.cover.source_synced {
                    ui.separator();
                    ui.label(
                        RichText::new("SYNCED FROM TYPESET / PDF")
                            .size(8.0)
                            .color(theme::ACCENT),
                    );
                }
            } else {
                let (width, height) = app.settings.layout_settings().sheet_size_mm();
                let unit = app.settings.unit;
                ui.label(
                    RichText::new(format!(
                        "{} · {} × {} {} · {:?}",
                        app.settings.mode.short_label(),
                        unit.format_value(width),
                        unit.format_value(height),
                        unit.label(),
                        app.settings.duplex.label()
                    ))
                    .size(8.5)
                    .color(theme::FAINT),
                );
                ui.separator();
                ui.label(
                    RichText::new(format!("{} source pages", app.plan.source_pages))
                        .size(8.5)
                        .color(theme::FAINT),
                );
            }
        });
    });
}

fn status_color(app: &FolioFoldApp) -> Color32 {
    if app.status.starts_with("Could not")
        || app.status.starts_with("Export failed")
        || app.status.starts_with("Cover export failed")
    {
        theme::ERROR
    } else if app.status.starts_with("Loaded")
        || app.status.starts_with("Exported")
        || app.status.starts_with("Imported")
        || app.status.starts_with("Saved")
        || app.status.starts_with("Opened")
        || app.status.starts_with("Cover synced")
        || app.status.starts_with("Typeset synced")
    {
        theme::SUCCESS
    } else {
        theme::ACCENT
    }
}

pub fn drag_overlay(ctx: &egui::Context, workspace: WorkspaceMode) {
    let count = ctx.input(|input| input.raw.hovered_files.len());
    if count == 0 {
        return;
    }
    let rect = ctx.content_rect();
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("folio-drop"));
    let painter = ctx.layer_painter(layer);
    painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(5, 8, 13, 230));
    painter.rect_stroke(
        rect.shrink(22.0),
        18,
        Stroke::new(2.0, theme::ACCENT),
        StrokeKind::Inside,
    );
    let center = rect.center();
    painter.circle_filled(center + Vec2::new(0.0, -52.0), 28.0, theme::ACCENT_GLOW);
    painter.rect_stroke(
        egui::Rect::from_center_size(center + Vec2::new(0.0, -52.0), Vec2::splat(30.0)),
        4,
        Stroke::new(2.0, theme::ACCENT),
        StrokeKind::Inside,
    );
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        match workspace {
            WorkspaceMode::TypesetStudio => "DROP EPUB, MARKDOWN, OR TEXT",
            WorkspaceMode::TextBlockImposition => "DROP PDF TO IMPOSE",
            WorkspaceMode::CoverCaseStudio => "DROP PDF TO SYNC COVER",
        },
        FontId::proportional(20.0),
        theme::TEXT,
    );
    painter.text(
        center + Vec2::new(0.0, 24.0),
        egui::Align2::CENTER_CENTER,
        if count == 1 {
            if workspace == WorkspaceMode::TypesetStudio {
                "Release to import and set type".to_string()
            } else {
                "Release to read the page tree".to_string()
            }
        } else {
            format!("Release to load the first of {count} files")
        },
        FontId::proportional(11.0),
        theme::MUTED,
    );
}

pub(crate) fn badge(ui: &mut egui::Ui, text: &str, fill: Color32, color: Color32) {
    Frame::new()
        .fill(fill)
        .corner_radius(6)
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(8.5).color(color));
        });
}

pub(crate) fn section_title(ui: &mut egui::Ui, title: &str, trailing: Option<&str>) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(theme::letter_spaced(title))
                .strong()
                .size(9.5)
                .color(theme::MUTED),
        );
        if let Some(trailing) = trailing {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(trailing).size(8.5).color(theme::FAINT));
            });
        }
    });
}

pub(crate) fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(theme::CARD)
        .corner_radius(10)
        .inner_margin(Margin::same(10))
        .stroke(Stroke::new(1.0, theme::BORDER))
        .show(ui, add);
}

pub(crate) fn selectable_chip(ui: &mut egui::Ui, selected: bool, label: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).size(10.0).color(if selected {
            theme::TEXT
        } else {
            theme::MUTED
        }))
        .fill(if selected {
            theme::ACCENT_DIM
        } else {
            Color32::from_rgb(24, 32, 44)
        })
        .stroke(Stroke::new(
            1.0,
            if selected {
                theme::ACCENT
            } else {
                theme::BORDER
            },
        ))
        .corner_radius(7)
        .min_size(Vec2::new(0.0, 26.0)),
    )
    .clicked()
}
