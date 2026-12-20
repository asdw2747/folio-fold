use std::path::PathBuf;

use egui::{
    Align, Align2, Color32, FontId, Frame, Layout, Margin, Pos2, Rect, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};

use crate::app::FolioFoldApp;
use crate::cover_art::{artwork_panel, SpineTextAlign, SpineTextDirection, SPINE_FONT_NAME};
use crate::cover_calc::{
    BoardPreset, CoverGeometry, CoverStyle, LineKind, PointMm, PrintSheet, RectMm, TemplateSheet,
    TextBlockMode, TextPaper, DPI_300,
};
use crate::cover_export::{print_page_layout, CoverExportKind};
use crate::cover_marks::{self, MarkMargins, TIGHT_MARGIN_WARNING_MM};
use crate::cover_studio::ArtSlot;
use crate::theme;

use super::{badge, card, section_title, selectable_chip};

const PANEL_LABEL_INK: Color32 = Color32::from_rgba_unmultiplied_const(45, 55, 72, 180);
const PANEL_LABEL_INK_LIGHT: Color32 = Color32::from_rgba_unmultiplied_const(241, 245, 249, 190);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpineLabelMode {
    Horizontal,
    Rotated,
    Hidden,
}

fn panel_label_size(panel_width: f32) -> f32 {
    (panel_width * 0.085).clamp(13.0, 26.0)
}

fn panel_label_ink(style: CoverStyle, background: [u8; 3]) -> Color32 {
    if style == CoverStyle::Hardcover {
        let luminance = 0.2126 * f32::from(background[0])
            + 0.7152 * f32::from(background[1])
            + 0.0722 * f32::from(background[2]);
        if luminance < 150.0 {
            return PANEL_LABEL_INK_LIGHT;
        }
    }
    PANEL_LABEL_INK
}

fn panel_dimension_label(width_mm: f64, height_mm: f64) -> String {
    format!("{width_mm:.1} × {height_mm:.1} mm")
}

fn spine_label_mode(rendered_width: f32) -> SpineLabelMode {
    if rendered_width < 4.0 {
        SpineLabelMode::Hidden
    } else if rendered_width < 36.0 {
        SpineLabelMode::Rotated
    } else {
        SpineLabelMode::Horizontal
    }
}

pub fn left_panel(app: &mut FolioFoldApp, ui: &mut Ui) {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(6.0);
            source_card(app, ui);
            ui.add_space(8.0);
            paper_card(app, ui);
            ui.add_space(8.0);
            style_card(app, ui);
            ui.add_space(8.0);
            artwork_card(app, ui);
            ui.add_space(10.0);
        });
}

fn source_card(app: &mut FolioFoldApp, ui: &mut Ui) {
    section_title(ui, "Source & text block", Some("SYNC"));
    let details = app.source.as_ref().map(|source| {
        (
            source.title.clone(),
            source.path.clone(),
            source.page_count(),
            source.uniform_page_size(),
        )
    });
    card(ui, |ui| {
        ui.label(
            RichText::new("TEXT BLOCK SIZING")
                .strong()
                .size(8.0)
                .color(theme::FAINT),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for mode in TextBlockMode::ALL {
                let selected = app.cover.settings.text_block_mode == mode;
                if selectable_chip(ui, selected, mode.label()) {
                    app.cover.settings.text_block_mode = mode;
                    if mode == TextBlockMode::Measured {
                        app.cover.source_synced = false;
                    }
                }
            }
        });
        let measured = app.cover.settings.is_measured_block();
        if measured {
            ui.label(
                RichText::new("Measured Text Block (post-trim physical ruler dimensions)")
                    .size(8.0)
                    .color(theme::FAINT),
            );
        }
        ui.add_space(4.0);

        if let Some((title, path, pages, uniform)) = details {
            ui.horizontal(|ui| {
                ui.label(RichText::new("PDF").strong().size(9.0).color(theme::ACCENT));
                ui.label(
                    RichText::new(theme::short_name(&title, 26))
                        .strong()
                        .size(11.0)
                        .color(theme::TEXT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    badge(
                        ui,
                        &format!("{pages} p"),
                        Color32::from_rgb(26, 34, 47),
                        theme::MUTED,
                    );
                });
            });
            ui.label(
                RichText::new(theme::short_name(&path.display().to_string(), 44))
                    .size(8.0)
                    .color(theme::FAINT),
            );
            if uniform.is_none() {
                ui.label(
                    RichText::new(
                        "Mixed page sizes detected; the median trim size is used for sync.",
                    )
                    .size(8.0)
                    .color(theme::WARNING),
                );
            }
        } else {
            ui.label(
                RichText::new("No PDF loaded — enter a standalone cover size below.")
                    .size(9.5)
                    .color(theme::MUTED),
            );
        }
        ui.add_space(4.0);

        if measured {
            labeled_mm_row(
                ui,
                "Measured width",
                &mut app.cover.settings.measured_width_mm,
                10.0,
                1000.0,
            );
            labeled_mm_row(
                ui,
                "Measured height",
                &mut app.cover.settings.measured_height_mm,
                10.0,
                1000.0,
            );
            labeled_mm_row(
                ui,
                "Measured spine",
                &mut app.cover.settings.measured_spine_mm,
                0.1,
                200.0,
            );
            match app.cover.settings.style {
                CoverStyle::Softcover => {
                    labeled_mm_row(
                        ui,
                        "Fore-edge wrap",
                        &mut app.cover.settings.fore_edge_allowance_mm,
                        0.0,
                        3.0,
                    );
                    labeled_mm_row(
                        ui,
                        "Spine fold wrap",
                        &mut app.cover.settings.spine_wrap_allowance_mm,
                        0.0,
                        1.5,
                    );
                    let settings = &app.cover.settings;
                    ui.label(
                        RichText::new(format!(
                            "Adjusted panel {:.1} × {:.1} mm · effective spine {:.2} mm (fore-edge +{:.1} mm, spine +{:.1} mm).",
                            settings.effective_trim_width_mm(),
                            settings.effective_trim_height_mm(),
                            settings.effective_spine_width_mm(),
                            settings.fore_edge_allowance_mm,
                            settings.spine_wrap_allowance_mm
                        ))
                        .size(8.0)
                        .color(theme::ACCENT),
                    );
                }
                CoverStyle::Hardcover => {
                    let settings = &app.cover.settings;
                    let strip = settings.measured_spine_mm + 2.0 * settings.board_thickness_mm();
                    ui.label(
                        RichText::new(format!(
                            "Measured dimensions apply directly. Cover squares ({:.1} mm, editable in Cover style) set the board overhang; spine strip = {:.2} + 2 × {:.2} = {:.2} mm.",
                            settings.squares_mm,
                            settings.measured_spine_mm,
                            settings.board_thickness_mm(),
                            strip
                        ))
                        .size(8.0)
                        .color(theme::ACCENT),
                    );
                }
            }
            ui.label(
                RichText::new(
                    "Leaves × caliper × swell is bypassed. PDF trim and sheet sync is paused while Measured mode is active.",
                )
                .size(8.0)
                .color(theme::FAINT),
            );
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new(RichText::new("Swap W / H").size(9.0)))
                    .clicked()
                {
                    app.cover.swap_trim();
                }
            });
        } else {
            let mut sync = app.cover.settings.sync_from_pdf;
            if ui
                .checkbox(
                    &mut sync,
                    RichText::new("Sync trim, sheets & signatures from PDF").size(9.0),
                )
                .changed()
            {
                app.cover.settings.sync_from_pdf = sync;
                if sync {
                    app.sync_cover_from_source();
                } else {
                    app.cover.source_synced = false;
                }
            }
            let synced = app.cover.settings.sync_from_pdf && app.source.is_some();
            if synced {
                ui.horizontal(|ui| {
                    badge(ui, "SYNCED", Color32::from_rgb(24, 46, 45), theme::ACCENT);
                    ui.label(
                        RichText::new(format!(
                            "{:.1} x {:.1} mm trim · {} leaves · {} signature{}",
                            app.cover.settings.trim_width_mm,
                            app.cover.settings.trim_height_mm,
                            app.cover.settings.sheet_count,
                            app.cover.settings.signature_count,
                            if app.cover.settings.signature_count == 1 {
                                ""
                            } else {
                                "s"
                            }
                        ))
                        .size(8.5)
                        .color(theme::MUTED),
                    );
                    if !app.cover.artwork.front_title.is_empty() {
                        ui.label(
                            RichText::new(format!("Title: {}", app.cover.artwork.front_title))
                                .size(8.5)
                                .color(theme::TEXT),
                        );
                    }
                    if !app.cover.artwork.front_subtitle.is_empty() {
                        ui.label(
                            RichText::new(format!(
                                "Subtitle: {}",
                                app.cover.artwork.front_subtitle
                            ))
                            .size(8.0)
                            .color(theme::MUTED),
                        );
                    }
                    if !app.cover.artwork.front_author.is_empty() {
                        ui.label(
                            RichText::new(format!("Author: {}", app.cover.artwork.front_author))
                                .size(8.0)
                                .color(theme::MUTED),
                        );
                    }
                });
            } else {
                labeled_mm_row(
                    ui,
                    "Trim width",
                    &mut app.cover.settings.trim_width_mm,
                    20.0,
                    1000.0,
                );
                labeled_mm_row(
                    ui,
                    "Trim height",
                    &mut app.cover.settings.trim_height_mm,
                    20.0,
                    1000.0,
                );
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Leaves").size(9.0).color(theme::MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add(
                            egui::DragValue::new(&mut app.cover.settings.sheet_count)
                                .range(1..=10_000)
                                .speed(1.0),
                        );
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Signatures").size(9.0).color(theme::MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add(
                            egui::DragValue::new(&mut app.cover.settings.signature_count)
                                .range(1..=1_000)
                                .speed(1.0),
                        );
                    });
                });
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        app.source.is_some(),
                        egui::Button::new(RichText::new("Use loaded PDF").size(9.0)),
                    )
                    .clicked()
                {
                    app.cover.settings.sync_from_pdf = true;
                    app.sync_cover_from_source();
                }
                if ui
                    .add(egui::Button::new(RichText::new("Swap W / H").size(9.0)))
                    .clicked()
                {
                    app.cover.swap_trim();
                }
            });
        }
    });
}

fn paper_card(app: &mut FolioFoldApp, ui: &mut Ui) {
    section_title(ui, "Paper stock & swell", None);
    card(ui, |ui| {
        if app.cover.settings.is_measured_block() {
            ui.label(
                RichText::new(
                    "Measured Text Block mode bypasses the leaves × caliper × swell spine formula; the controls below are kept for Calculated mode.",
                )
                .size(8.0)
                .color(theme::FAINT),
            );
            ui.add_space(3.0);
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Paper").size(9.0).color(theme::MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut paper = app.cover.settings.paper;
                egui::ComboBox::from_id_salt("cover-paper-stock")
                    .selected_text(paper.label())
                    .width(168.0)
                    .show_ui(ui, |ui| {
                        for preset in TextPaper::ALL {
                            ui.selectable_value(
                                &mut paper,
                                preset,
                                format!("{} · {}", preset.label(), preset.detail()),
                            );
                        }
                    });
                app.cover.settings.paper = paper;
            });
        });
        if app.cover.settings.paper == TextPaper::Custom {
            labeled_mm_row(
                ui,
                "Caliper / sheet",
                &mut app.cover.settings.custom_caliper_mm,
                0.02,
                2.0,
            );
        } else {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Caliper").size(9.0).color(theme::MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:.3} mm / sheet", app.cover.settings.caliper_mm()))
                            .size(9.0)
                            .color(theme::TEXT),
                    );
                });
            });
        }

        ui.horizontal(|ui| {
            let mm_formula = app.cover.settings.spine_formula
                == crate::cover_calc::SpineFormula::MillimeterSwell;
            ui.label(
                RichText::new(if mm_formula {
                    "Sewing swell (mm)"
                } else {
                    "Sewing swell"
                })
                .size(9.0)
                .color(theme::MUTED),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if mm_formula {
                    let mut swell = app.cover.settings.swell_mm;
                    if ui
                        .add(
                            egui::Slider::new(&mut swell, 0.0..=10.0)
                                .fixed_decimals(2)
                                .suffix(" mm"),
                        )
                        .changed()
                    {
                        app.cover.settings.swell_mm = swell;
                    }
                } else {
                    let mut swell = app.cover.settings.swell_percent;
                    if ui
                        .add(
                            egui::Slider::new(&mut swell, 0.0..=30.0)
                                .fixed_decimals(1)
                                .suffix(" %"),
                        )
                        .changed()
                    {
                        app.cover.settings.swell_percent = swell;
                    }
                }
            });
        });
        let settings = &app.cover.settings;
        if settings.is_measured_block() {
            ui.label(
                RichText::new(format!(
                    "Theoretical formula bypassed · measured spine {:.2} mm · wrap-adjusted {:.2} mm",
                    settings.measured_spine_mm,
                    settings.effective_spine_width_mm()
                ))
                .size(8.5)
                .color(theme::ACCENT),
            );
        } else {
            let formula = match settings.spine_formula {
                crate::cover_calc::SpineFormula::PercentSwell => format!(
                    "{} leaves × {:.3} mm × {:.2} swell = {:.2} mm spine",
                    settings.sheet_count,
                    settings.caliper_mm(),
                    1.0 + settings.swell_percent / 100.0,
                    settings.spine_width_mm()
                ),
                crate::cover_calc::SpineFormula::MillimeterSwell => format!(
                    "{} leaves × {:.3} mm + {:.2} mm swell = {:.2} mm spine",
                    settings.sheet_count,
                    settings.caliper_mm(),
                    settings.swell_mm,
                    settings.spine_width_mm()
                ),
            };
            ui.label(RichText::new(formula).size(8.5).color(theme::ACCENT));
        }
        ui.label(
            RichText::new(format!(
                "{} signatures · signature count is synced for reference",
                settings.signature_count
            ))
            .size(8.0)
            .color(theme::FAINT),
        );
    });
}

fn style_card(app: &mut FolioFoldApp, ui: &mut Ui) {
    section_title(ui, "Cover style", None);
    card(ui, |ui| {
        for style in CoverStyle::ALL {
            let selected = app.cover.settings.style == style;
            let button = egui::Button::new(
                RichText::new(format!("{}\n{}", style.label(), style.detail()))
                    .size(9.5)
                    .color(if selected { theme::TEXT } else { theme::MUTED }),
            )
            .fill(if selected {
                theme::CARD_ACTIVE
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
            .min_size(Vec2::new(ui.available_width(), 42.0));
            if ui.add(button).clicked() {
                app.cover.set_style(style);
            }
            ui.add_space(3.0);
        }

        ui.add_space(3.0);
        match app.cover.settings.style {
            CoverStyle::Softcover => {
                let mut bleed = app.cover.settings.softcover_bleed;
                if ui
                    .checkbox(&mut bleed, RichText::new("Trim bleed").size(9.0))
                    .changed()
                {
                    app.cover.settings.softcover_bleed = bleed;
                }
                if app.cover.settings.softcover_bleed {
                    labeled_mm_row(
                        ui,
                        "Bleed",
                        &mut app.cover.settings.softcover_bleed_mm,
                        0.0,
                        20.0,
                    );
                }
                ui.label(
                    RichText::new(if app.cover.settings.is_measured_block() {
                        "The wrap adds two measured panels and the effective spine. \
                         Creases are drawn one wrap-adjusted spine apart."
                    } else {
                        "The wrap adds two trim panels and the calculated spine. \
                         Creases are drawn exactly one spine apart."
                    })
                    .size(8.0)
                    .color(theme::FAINT),
                );
            }
            CoverStyle::Hardcover => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Board").size(9.0).color(theme::MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut board = app.cover.settings.board;
                        egui::ComboBox::from_id_salt("cover-board-thickness")
                            .selected_text(board.label())
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for preset in BoardPreset::ALL {
                                    ui.selectable_value(&mut board, preset, preset.label());
                                }
                            });
                        app.cover.settings.board = board;
                    });
                });
                if app.cover.settings.board == BoardPreset::Custom {
                    labeled_mm_row(
                        ui,
                        "Board thickness",
                        &mut app.cover.settings.custom_board_mm,
                        0.2,
                        5.0,
                    );
                }
                labeled_mm_row(
                    ui,
                    "Cover squares",
                    &mut app.cover.settings.squares_mm,
                    0.0,
                    20.0,
                );
                labeled_mm_row(
                    ui,
                    "Hinge gap",
                    &mut app.cover.settings.hinge_gap_mm,
                    0.0,
                    20.0,
                );
                labeled_mm_row(
                    ui,
                    "Bookcloth turn-in",
                    &mut app.cover.settings.turn_in_mm,
                    0.0,
                    40.0,
                );
                let mut gesso = app.cover.settings.gesso_panel;
                if ui
                    .checkbox(
                        &mut gesso,
                        RichText::new("Gesso Paint Panel guide").size(9.0),
                    )
                    .changed()
                {
                    app.cover.settings.gesso_panel = gesso;
                }
                if app.cover.settings.gesso_panel {
                    labeled_mm_row(
                        ui,
                        "Gesso inset",
                        &mut app.cover.settings.gesso_margin_mm,
                        0.0,
                        200.0,
                    );
                }
                ui.label(
                    RichText::new(if app.cover.settings.is_measured_block() {
                        "Measured block uses these Cover squares for board overhang. The spine \
                         strip is measured spine + 2 × board thickness; cloth adds turn-in."
                    } else {
                        "Board width subtracts the hinge gap and board thickness so the \
                         spine strip stays centred. The cloth wrap adds turn-in on all sides."
                    })
                    .size(8.0)
                    .color(theme::FAINT),
                );
            }
        }
        if let Ok(geometry) = app.cover.geometry() {
            for warning in geometry.warnings.iter().take(2) {
                ui.label(RichText::new(warning).size(8.0).color(theme::WARNING));
            }
        }
    });
}

fn artwork_card(app: &mut FolioFoldApp, ui: &mut Ui) {
    section_title(ui, "Cover artwork & spine", None);
    card(ui, |ui| {
        art_row(app, ui, ArtSlot::Front);
        ui.add_space(4.0);
        art_row(app, ui, ArtSlot::Back);
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(5.0);
        ui.label(
            RichText::new("SPINE TYPOGRAPHY")
                .strong()
                .size(8.0)
                .color(theme::FAINT),
        );
        ui.add(
            egui::TextEdit::singleline(&mut app.cover.artwork.spine_text.text)
                .hint_text("Title on the spine")
                .desired_width(ui.available_width()),
        );
        labeled_mm_row(
            ui,
            "Text size",
            &mut app.cover.artwork.spine_text.size_mm,
            2.0,
            20.0,
        );
        ui.horizontal(|ui| {
            ui.label(RichText::new("Direction").size(9.0).color(theme::MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for direction in SpineTextDirection::ALL {
                    if selectable_chip(
                        ui,
                        app.cover.artwork.spine_text.direction == direction,
                        direction.short_label(),
                    ) {
                        app.cover.artwork.spine_text.direction = direction;
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Alignment").size(9.0).color(theme::MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for alignment in SpineTextAlign::ALL {
                    if selectable_chip(
                        ui,
                        app.cover.artwork.spine_text.alignment == alignment,
                        alignment.label(),
                    ) {
                        app.cover.artwork.spine_text.alignment = alignment;
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Text colour").size(9.0).color(theme::MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.color_edit_button_srgb(&mut app.cover.artwork.spine_text.color);
                ui.label(RichText::new("Stock / cloth").size(9.0).color(theme::MUTED));
                ui.color_edit_button_srgb(&mut app.cover.artwork.background);
            });
        });
        if !app.cover.artwork.spine_text.text.trim().is_empty()
            && app.cover.settings.effective_spine_width_mm()
                < app.cover.artwork.spine_text.size_mm * 1.25
        {
            ui.label(
                RichText::new("Text is large for this spine width; it will auto-fit when printed.")
                    .size(8.0)
                    .color(theme::WARNING),
            );
        }
    });
}

fn art_row(app: &mut FolioFoldApp, ui: &mut Ui, slot: ArtSlot) {
    let image = app
        .cover
        .image(slot)
        .map(|image| (image.width, image.height, image.path.clone()));
    let loading = app.cover.loading_art == Some(slot);
    Frame::new()
        .fill(Color32::from_rgb(17, 23, 34))
        .corner_radius(7)
        .inner_margin(Margin::symmetric(7, 5))
        .stroke(Stroke::new(1.0, theme::BORDER_FAINT))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(slot.label().to_uppercase())
                        .strong()
                        .size(8.0)
                        .color(if image.is_some() {
                            theme::ACCENT
                        } else {
                            theme::FAINT
                        }),
                );
                if loading {
                    ui.add(egui::Spinner::new().size(10.0).color(theme::ACCENT));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(RichText::new("Clear").size(8.5)))
                        .clicked()
                    {
                        app.cover.clear_art(slot);
                        app.mark_project_dirty();
                    }
                    if ui
                        .add(egui::Button::new(RichText::new("Choose…").size(8.5)))
                        .clicked()
                    {
                        let initial = app
                            .source
                            .as_ref()
                            .and_then(|source| source.path.parent())
                            .map(PathBuf::from);
                        app.cover
                            .open_art_dialog(slot, ui.ctx(), initial.as_deref());
                        app.mark_project_dirty();
                    }
                });
            });
            if let Some((width, height, path)) = image {
                ui.label(
                    RichText::new(format!(
                        "{} · {} × {} px",
                        theme::short_name(
                            &path
                                .file_name()
                                .map(|name| name.to_string_lossy().to_string())
                                .unwrap_or_default(),
                            28
                        ),
                        width,
                        height
                    ))
                    .size(8.0)
                    .color(theme::MUTED),
                );
            } else {
                ui.label(
                    RichText::new("PNG, JPG, WebP, or JPEG XL")
                        .size(8.0)
                        .color(theme::FAINT),
                );
            }
        });
}

pub fn right_panel(app: &mut FolioFoldApp, ui: &mut Ui) {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(6.0);
            summary_card(app, ui);
            ui.add_space(8.0);
            cut_list_card(app, ui);
            ui.add_space(8.0);
            export_card(app, ui);
            ui.add_space(8.0);
            legend_card(ui);
            ui.add_space(8.0);
            log_card(app, ui);
            ui.add_space(10.0);
        });
}

fn summary_card(app: &FolioFoldApp, ui: &mut Ui) {
    section_title(
        ui,
        "Cover summary",
        Some(app.cover.settings.style.short_label()),
    );
    match app.cover.geometry() {
        Ok(geometry) => {
            if let Some((measured_width, measured_height, measured_spine)) =
                app.cover.settings.measured_block_mm()
            {
                metric_tile(
                    ui,
                    "MEASURED BLOCK",
                    &format!("{measured_width:.1} × {measured_height:.1} × {measured_spine:.2} mm"),
                    theme::VIOLET,
                );
                ui.add_space(4.0);
                metric_tile(
                    ui,
                    "ADJUSTED WRAP",
                    &format!(
                        "{:.1} × {:.1} mm",
                        geometry.full_width_mm, geometry.full_height_mm
                    ),
                    theme::ACCENT,
                );
                ui.add_space(4.0);
                ui.columns(2, |columns| match geometry.style {
                    CoverStyle::Softcover => {
                        metric_tile(
                            &mut columns[0],
                            "EFFECTIVE PANEL",
                            &format!(
                                "{:.1} × {:.1} mm",
                                geometry.trim_width_mm, geometry.trim_height_mm
                            ),
                            theme::TEXT,
                        );
                        metric_tile(
                            &mut columns[1],
                            "EFFECTIVE SPINE",
                            &format!("{:.2} mm", geometry.spine_width_mm),
                            theme::VIOLET,
                        );
                    }
                    CoverStyle::Hardcover => {
                        metric_tile(
                            &mut columns[0],
                            "BOARD",
                            &format!(
                                "{:.1} × {:.1} mm",
                                geometry.back_panel.width, geometry.back_panel.height
                            ),
                            theme::TEXT,
                        );
                        let strip = geometry
                            .spine_strip
                            .map(|strip| strip.width)
                            .unwrap_or(geometry.spine_width_mm + 2.0 * geometry.board_thickness_mm);
                        metric_tile(
                            &mut columns[1],
                            "SPINE STRIP",
                            &format!("{strip:.2} mm"),
                            theme::VIOLET,
                        );
                    }
                });
                return;
            }
            ui.columns(2, |columns| {
                metric_tile(
                    &mut columns[0],
                    "FULL WRAP",
                    &format!(
                        "{:.1} × {:.1} mm",
                        geometry.full_width_mm, geometry.full_height_mm
                    ),
                    theme::ACCENT,
                );
                metric_tile(
                    &mut columns[1],
                    "SPINE",
                    &format!("{:.2} mm", geometry.spine_width_mm),
                    theme::VIOLET,
                );
            });
            ui.columns(2, |columns| {
                metric_tile(
                    &mut columns[0],
                    "TRIM",
                    &format!(
                        "{:.1} × {:.1} mm",
                        geometry.trim_width_mm, geometry.trim_height_mm
                    ),
                    theme::TEXT,
                );
                metric_tile(
                    &mut columns[1],
                    "SHEETS / SIGS",
                    &format!(
                        "{} / {}",
                        app.cover.settings.sheet_count, app.cover.settings.signature_count
                    ),
                    theme::WARNING,
                );
            });
        }
        Err(error) => {
            card(ui, |ui| {
                ui.label(
                    RichText::new("Cover geometry needs attention")
                        .strong()
                        .size(10.0)
                        .color(theme::ERROR),
                );
                ui.label(RichText::new(error).size(8.5).color(theme::MUTED));
            });
        }
    }
}

fn metric_tile(ui: &mut Ui, label: &str, value: &str, accent: Color32) {
    let width = ui.available_width().max(60.0);
    Frame::new()
        .fill(theme::CARD)
        .corner_radius(9)
        .inner_margin(Margin::symmetric(8, 7))
        .stroke(Stroke::new(1.0, theme::BORDER))
        .show(ui, |ui| {
            ui.set_width((width - 18.0).max(40.0));
            ui.label(RichText::new(label).size(7.0).color(theme::FAINT));
            ui.label(RichText::new(value).size(14.0).color(accent).strong());
        });
}

fn cut_list_card(app: &FolioFoldApp, ui: &mut Ui) {
    section_title(ui, "Cut list", Some("MM"));
    let Ok(geometry) = app.cover.geometry() else {
        return;
    };
    card(ui, |ui| {
        for piece in &geometry.pieces {
            Frame::new()
                .fill(Color32::from_rgb(17, 23, 34))
                .corner_radius(7)
                .inner_margin(Margin::symmetric(8, 6))
                .stroke(Stroke::new(1.0, theme::BORDER_FAINT))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(piece.name)
                                .strong()
                                .size(9.5)
                                .color(theme::TEXT),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{:.1} × {:.1} mm{}",
                                    piece.width_mm,
                                    piece.height_mm,
                                    if piece.count > 1 {
                                        format!("  ×{}", piece.count)
                                    } else {
                                        String::new()
                                    }
                                ))
                                .size(9.5)
                                .color(theme::ACCENT),
                            );
                        });
                    });
                    ui.label(RichText::new(piece.note).size(7.5).color(theme::FAINT));
                });
            ui.add_space(3.0);
        }
        ui.label(
            RichText::new(
                "All cut dimensions are exact millimetres. Print a test piece before cutting stock.",
            )
            .size(8.0)
            .color(theme::FAINT),
        );
    });
}

fn export_card(app: &mut FolioFoldApp, ui: &mut Ui) {
    section_title(ui, "Print & cutting exports", None);
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Template sheet")
                    .size(9.0)
                    .color(theme::MUTED),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut sheet = app.cover.settings.template_sheet;
                egui::ComboBox::from_id_salt("cover-template-sheet")
                    .selected_text(sheet.label())
                    .width(178.0)
                    .show_ui(ui, |ui| {
                        for preset in TemplateSheet::ALL {
                            ui.selectable_value(&mut sheet, preset, preset.label());
                        }
                    });
                app.cover.settings.template_sheet = sheet;
            });
        });
        ui.add_space(4.0);
        ui.checkbox(
            &mut app.cover.settings.include_trim_marks,
            RichText::new("Include Trim & Score Marks").size(9.0),
        );
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Print PDF page")
                    .size(9.0)
                    .color(theme::MUTED),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut sheet = app.cover.settings.print_sheet;
                egui::ComboBox::from_id_salt("cover-print-sheet")
                    .selected_text(sheet.label())
                    .width(178.0)
                    .show_ui(ui, |ui| {
                        for preset in PrintSheet::ALL {
                            ui.selectable_value(&mut sheet, preset, preset.label());
                        }
                    });
                app.cover.settings.print_sheet = sheet;
            });
        });
        let geometry = app.cover.geometry().ok();
        let print_layout = geometry
            .as_ref()
            .map(|geometry| print_page_layout(geometry, &app.cover.settings));
        if app.cover.settings.include_trim_marks {
            ui.label(
                RichText::new(
                    "Crop, spine, and hinge marks print in the white margin. The PNG stays unmarked.",
                )
                .size(8.0)
                .color(theme::FAINT),
            );
        }
        if let (Some(geometry), Some(Ok(layout))) = (geometry.as_ref(), print_layout.as_ref()) {
            if app.cover.settings.include_trim_marks {
                let margins = layout.cover_margins_mm(geometry);
                let min_margin = margins.min_margin();
                if min_margin < TIGHT_MARGIN_WARNING_MM {
                    ui.label(
                        RichText::new(format!(
                            "Tight sheet margin: {min_margin:.1} mm. Marks are shortened near the edge; use US Legal · portrait or reduce bleed for more clearance."
                        ))
                        .size(8.0)
                        .color(theme::WARNING),
                    );
                }
            }
        }
        if let Some(Err(error)) = print_layout.as_ref() {
            ui.label(
                RichText::new(error.to_string())
                    .size(8.0)
                    .color(theme::WARNING),
            );
        }
        let template_pages = app.cover.template_pages();
        let (pixel_width, pixel_height) = geometry
            .as_ref()
            .map(|geometry| geometry.pixel_size(DPI_300))
            .unwrap_or((0, 0));
        let ready = !app.cover.exporting && app.cover.loading_art.is_none() && geometry.is_some();
        let template_ready = ready && template_pages.is_some();
        let print_ready = ready && print_layout.as_ref().is_some_and(|layout| layout.is_ok());
        ui.add_space(4.0);
        let template_label = if app.cover.exporting {
            "Building cover export…"
        } else {
            "Export Cutting & Scoring Template PDF"
        };
        if ui
            .add_enabled(
                template_ready,
                egui::Button::new(RichText::new(template_label).size(10.0))
                    .fill(theme::ACCENT_DIM)
                    .min_size(Vec2::new(ui.available_width(), 31.0)),
            )
            .clicked()
        {
            export_dialog(app, CoverExportKind::TemplatePdf);
        }
        if let Some(pages) = template_pages {
            ui.label(
                RichText::new(format!(
                    "Tiles across {pages} {} sheet(s) at 1:1 · {:.1} mm overlap",
                    app.cover.settings.template_sheet.label(),
                    app.cover.settings.template_overlap_mm
                ))
                .size(8.0)
                .color(theme::FAINT),
            );
        } else if geometry.is_some() {
            ui.label(
                RichText::new("Template tiling is invalid for the current cover settings.")
                    .size(8.0)
                    .color(theme::WARNING),
            );
        }
        ui.add_space(4.0);
        if ui
            .add_enabled(
                print_ready,
                egui::Button::new(RichText::new("Export Print-Ready Cover PDF").size(10.0))
                    .fill(Color32::from_rgb(24, 32, 44))
                    .stroke(Stroke::new(1.0, theme::ACCENT_DIM))
                    .min_size(Vec2::new(ui.available_width(), 29.0)),
            )
            .clicked()
        {
            export_dialog(app, CoverExportKind::PrintPdf);
        }
        ui.add_space(3.0);
        if ui
            .add_enabled(
                ready,
                egui::Button::new(RichText::new("Export 300 DPI Cover PNG").size(10.0))
                    .fill(Color32::from_rgb(24, 32, 44))
                    .stroke(Stroke::new(1.0, theme::ACCENT_DIM))
                    .min_size(Vec2::new(ui.available_width(), 29.0)),
            )
            .clicked()
        {
            export_dialog(app, CoverExportKind::Png300);
        }
        if pixel_width > 0 {
            ui.label(
                RichText::new(format!(
                    "Print raster: {pixel_width} × {pixel_height} px · 300 DPI · 11811 px/m"
                ))
                .size(8.0)
                .color(theme::FAINT),
            );
        }
        if let Some(report) = &app.cover.last_export {
            ui.add_space(5.0);
            ui.label(
                RichText::new(format!(
                    "Wrote {} · {} page(s) · {:.1} KB",
                    theme::short_name(
                        report
                            .path
                            .file_name()
                            .map(|name| name.to_string_lossy().to_string())
                            .unwrap_or_default()
                            .as_str(),
                        30
                    ),
                    report.pages,
                    report.bytes as f64 / 1024.0
                ))
                .size(8.5)
                .color(theme::SUCCESS),
            );
        }
        if app.cover.exporting {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(11.0).color(theme::ACCENT));
                ui.label(
                    RichText::new("Rendering cover raster and PDF pages…")
                        .size(8.5)
                        .color(theme::MUTED),
                );
            });
        }
    });
}

pub fn export_dialog(app: &mut FolioFoldApp, kind: CoverExportKind) {
    let suggested = {
        let source = app.source.as_ref();
        app.cover.suggested_export_name(source, kind)
    };
    let source_dir = app
        .source
        .as_ref()
        .and_then(|source| source.path.parent())
        .map(PathBuf::from);
    let mut dialog = rfd::FileDialog::new()
        .set_title(kind.label())
        .set_file_name(suggested)
        .add_filter(
            if kind == CoverExportKind::Png300 {
                "PNG image"
            } else {
                "PDF document"
            },
            &[kind.extension()],
        );
    if let Some(directory) = source_dir {
        dialog = dialog.set_directory(directory);
    }
    let Some(mut path) = dialog.save_file() else {
        return;
    };
    if path.extension().is_none() {
        path.set_extension(kind.extension());
    }
    let source_path = app.source.as_ref().map(|source| source.path.clone());
    if source_path
        .as_deref()
        .is_some_and(|source| crate::pdf::paths_conflict(source, &path))
    {
        crate::app::show_error_dialog(
            "FolioFold — Cover Export",
            "Choose an output name different from the source PDF.",
        );
        return;
    }
    let context = app.ctx.clone();
    app.cover
        .start_export(kind, path, source_path.as_deref(), &context);
}

fn legend_card(ui: &mut Ui) {
    section_title(ui, "Legend", None);
    card(ui, |ui| {
        legend_row(ui, theme::TRIM_MARK, "Cut / trim line", false);
        legend_row(ui, theme::FOLD_MARK, "Score / crease / hinge", true);
        legend_row(ui, theme::BORDER, "Placement guide", true);
        legend_row(ui, theme::VIOLET, "Gesso Paint Panel guide", true);
    });
}

fn legend_row(ui: &mut Ui, color: Color32, label: &str, dashed: bool) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(22.0, 8.0), Sense::hover());
        if dashed {
            let mut x = rect.left();
            while x < rect.right() {
                let end = (x + 5.0).min(rect.right());
                ui.painter().line_segment(
                    [
                        Pos2::new(x, rect.center().y),
                        Pos2::new(end, rect.center().y),
                    ],
                    Stroke::new(1.5, color),
                );
                x += 8.0;
            }
        } else {
            ui.painter().line_segment(
                [
                    Pos2::new(rect.left(), rect.center().y),
                    Pos2::new(rect.right(), rect.center().y),
                ],
                Stroke::new(1.5, color),
            );
        }
        ui.label(RichText::new(label).size(8.5).color(theme::MUTED));
    });
}

fn log_card(app: &FolioFoldApp, ui: &mut Ui) {
    egui::CollapsingHeader::new(
        RichText::new("Activity log")
            .strong()
            .size(9.5)
            .color(theme::MUTED),
    )
    .id_salt("folio-cover-log")
    .show(ui, |ui| {
        Frame::new()
            .fill(Color32::from_rgb(10, 14, 21))
            .corner_radius(7)
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                if app.logs.is_empty() {
                    ui.label(
                        RichText::new("No activity yet.")
                            .size(8.5)
                            .color(theme::FAINT),
                    );
                }
                for line in app.logs.iter().rev().take(12) {
                    ui.label(RichText::new(line).size(8.0).color(theme::FAINT));
                }
            });
    });
}

fn labeled_mm_row(ui: &mut Ui, label: &str, value: &mut f64, min: f64, max: f64) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(9.0).color(theme::MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut current = *value;
            let response = ui.add(
                egui::DragValue::new(&mut current)
                    .range(min..=max)
                    .speed(0.1)
                    .fixed_decimals(1)
                    .suffix(" mm"),
            );
            if response.changed() {
                *value = current;
            }
        });
    });
}

pub fn canvas(app: &mut FolioFoldApp, ui: &mut Ui) {
    ui.add_space(2.0);
    canvas_header(app, ui);
    ui.add_space(6.0);
    let available = ui.available_size();
    let (canvas, response) = ui.allocate_exact_size(
        available.max(Vec2::new(100.0, 100.0)),
        Sense::click_and_drag(),
    );
    let painter = ui.painter_at(canvas);
    painter.rect_filled(canvas, 12, Color32::from_rgb(11, 15, 23));
    painter.rect_stroke(
        canvas,
        12,
        Stroke::new(1.0, theme::BORDER),
        StrokeKind::Inside,
    );

    if response.hovered() {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll.abs() > 0.1 {
            app.cover.zoom = (app.cover.zoom * (1.0 + scroll * 0.0015)).clamp(1.0, 4.0);
            if app.cover.zoom <= 1.001 {
                app.cover.pan = Vec2::ZERO;
            }
        }
    }
    if response.dragged_by(egui::PointerButton::Primary) && app.cover.zoom > 1.001 {
        app.cover.pan += response.drag_delta();
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if response.hovered() && app.cover.zoom > 1.001 {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    if response.double_clicked() {
        app.cover.zoom = 1.0;
        app.cover.pan = Vec2::ZERO;
    }

    let geometry = match app.cover.geometry() {
        Ok(geometry) => geometry,
        Err(error) => {
            draw_error(&painter, canvas, &error);
            return;
        }
    };
    let full_width = geometry.full_width_mm as f32;
    let full_height = geometry.full_height_mm as f32;
    let show_marks = app.cover.settings.include_trim_marks && app.cover.preview_trim_marks;
    let mark_margin = if show_marks {
        cover_marks::MARK_MARGIN_MM as f32
    } else {
        0.0
    };
    let page_width = full_width + mark_margin * 2.0;
    let page_height = full_height + mark_margin * 2.0;
    let inset = 76.0f32;
    let fit = ((canvas.width() - inset * 2.0).max(40.0) / page_width)
        .min((canvas.height() - inset * 2.0).max(40.0) / page_height)
        .max(0.01);
    let scale = fit * app.cover.zoom;
    let origin = Pos2::new(
        canvas.center().x - page_width * scale * 0.5 + mark_margin * scale + app.cover.pan.x,
        canvas.center().y - page_height * scale * 0.5 + mark_margin * scale + app.cover.pan.y,
    );
    let view = CoverView { origin, scale };
    let stock_color = Color32::from_rgb(
        app.cover.artwork.background[0],
        app.cover.artwork.background[1],
        app.cover.artwork.background[2],
    );
    if show_marks {
        let sheet = view.rect(RectMm::new(
            -f64::from(mark_margin),
            -f64::from(mark_margin),
            f64::from(page_width),
            f64::from(page_height),
        ));
        painter.rect_filled(
            sheet.translate(Vec2::new(3.0, 5.0)),
            4,
            Color32::from_rgba_unmultiplied(0, 0, 0, 75),
        );
        painter.rect_filled(sheet, 4, Color32::from_rgb(247, 245, 240));
        painter.rect_stroke(
            sheet,
            4,
            Stroke::new(1.0, theme::BORDER_FAINT),
            StrokeKind::Inside,
        );
    }
    let paper = view.rect(geometry.full_rect());
    painter.rect_filled(
        paper.translate(Vec2::new(4.0, 7.0)),
        4,
        Color32::from_rgba_unmultiplied(0, 0, 0, 90),
    );
    painter.rect_filled(paper, 3, stock_color);
    painter.rect_stroke(
        paper,
        3,
        Stroke::new(1.0, theme::PAPER_EDGE),
        StrokeKind::Inside,
    );

    let label_ink = panel_label_ink(geometry.style, app.cover.artwork.background);
    draw_art(app, &painter, &geometry, &view, ArtSlot::Back, true);
    draw_art(app, &painter, &geometry, &view, ArtSlot::Front, false);
    draw_guides(&painter, &geometry, &view);
    draw_panel_labels(app, &painter, &geometry, &view, label_ink);
    draw_spine_text_preview(app, &painter, &geometry, &view);
    if show_marks {
        draw_trim_marks_preview(&painter, &geometry, &app.cover.settings, &view);
    }
    if app.cover.show_callouts {
        draw_dimensions(&painter, &geometry, &view, &paper);
    }
    draw_legend(&painter, &canvas);
    draw_view_label(&painter, &canvas, app.cover.zoom);
    draw_busy(&painter, &canvas, app);
}

fn canvas_header(app: &mut FolioFoldApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("COVER BLUEPRINT")
                .strong()
                .size(11.0)
                .color(theme::TEXT),
        );
        badge(
            ui,
            app.cover.settings.style.short_label(),
            Color32::from_rgb(26, 34, 47),
            theme::ACCENT,
        );
        badge(
            ui,
            if app.cover.source_synced {
                "SYNCED FROM PDF"
            } else {
                "MANUAL"
            },
            Color32::from_rgb(26, 34, 47),
            if app.cover.source_synced {
                theme::ACCENT
            } else {
                theme::MUTED
            },
        );
        let settings = &app.cover.settings;
        let summary = if settings.is_measured_block() {
            format!(
                "{:.1} × {:.1} mm measured · spine {:.2} mm",
                settings.measured_width_mm,
                settings.measured_height_mm,
                settings.effective_spine_width_mm()
            )
        } else {
            format!(
                "{:.1} × {:.1} mm · spine {:.2} mm",
                settings.trim_width_mm,
                settings.trim_height_mm,
                settings.effective_spine_width_mm()
            )
        };
        ui.label(RichText::new(summary).size(8.5).color(theme::FAINT));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new("Fit").size(9.0))
                        .min_size(Vec2::new(36.0, 23.0)),
                )
                .on_hover_text("Reset zoom and pan")
                .clicked()
            {
                app.cover.zoom = 1.0;
                app.cover.pan = Vec2::ZERO;
            }
            if ui
                .add(
                    egui::Button::new(RichText::new("+").size(10.0))
                        .min_size(Vec2::new(28.0, 23.0)),
                )
                .clicked()
            {
                app.cover.zoom = (app.cover.zoom * 1.2).clamp(1.0, 4.0);
            }
            if ui
                .add(
                    egui::Button::new(RichText::new("−").size(10.0))
                        .min_size(Vec2::new(28.0, 23.0)),
                )
                .clicked()
            {
                app.cover.zoom = (app.cover.zoom / 1.2).max(1.0);
                if app.cover.zoom <= 1.001 {
                    app.cover.pan = Vec2::ZERO;
                }
            }
            ui.checkbox(
                &mut app.cover.show_callouts,
                RichText::new("Dimensions").size(9.0),
            );
            ui.add_enabled(
                app.cover.settings.include_trim_marks,
                egui::Checkbox::new(
                    &mut app.cover.preview_trim_marks,
                    RichText::new("Trim + score").size(9.0),
                ),
            )
            .on_hover_text("Preview Trim & Score Marks");
        });
    });
}

#[derive(Clone, Copy)]
struct CoverView {
    origin: Pos2,
    scale: f32,
}

impl CoverView {
    fn point(self, point: PointMm) -> Pos2 {
        Pos2::new(
            self.origin.x + point.x as f32 * self.scale,
            self.origin.y + point.y as f32 * self.scale,
        )
    }

    fn rect(self, rect: RectMm) -> Rect {
        Rect::from_two_pos(
            self.point(PointMm::new(rect.x, rect.y)),
            self.point(PointMm::new(rect.right(), rect.bottom())),
        )
    }
}

fn draw_art(
    app: &FolioFoldApp,
    painter: &egui::Painter,
    geometry: &CoverGeometry,
    view: &CoverView,
    slot: ArtSlot,
    back: bool,
) {
    let rect = view.rect(artwork_panel(geometry, back));
    if let Some(texture) = app.cover.texture(slot) {
        let size = texture.size_vec2();
        let target_aspect = rect.width() / rect.height().max(1.0);
        let texture_aspect = size.x / size.y.max(1.0);
        let uv = if texture_aspect > target_aspect {
            let fraction = target_aspect / texture_aspect;
            let u0 = (1.0 - fraction) * 0.5;
            Rect::from_min_max(Pos2::new(u0, 0.0), Pos2::new(1.0 - u0, 1.0))
        } else {
            let fraction = texture_aspect / target_aspect;
            let v0 = (1.0 - fraction) * 0.5;
            Rect::from_min_max(Pos2::new(0.0, v0), Pos2::new(1.0, 1.0 - v0))
        };
        painter
            .with_clip_rect(rect)
            .image(texture.id(), rect, uv, Color32::WHITE);
    } else {
        let clipped = painter.with_clip_rect(rect);
        clipped.rect_stroke(
            rect.shrink(1.0),
            2,
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(77, 208, 200, 60)),
            StrokeKind::Inside,
        );
        clipped.text(
            rect.center(),
            Align2::CENTER_CENTER,
            if back { "BACK ART" } else { "FRONT ART" },
            FontId::proportional(8.0),
            Color32::from_rgba_unmultiplied(88, 102, 122, 180),
        );
    }
}

fn draw_trim_marks_preview(
    painter: &egui::Painter,
    geometry: &CoverGeometry,
    settings: &crate::cover_calc::CoverSettings,
    view: &CoverView,
) {
    let color = Color32::from_rgb(
        cover_marks::MARK_COLOR_RGB[0],
        cover_marks::MARK_COLOR_RGB[1],
        cover_marks::MARK_COLOR_RGB[2],
    );
    let stroke = Stroke::new(1.0, color);
    let margins = print_page_layout(geometry, settings)
        .map(|layout| layout.cover_margins_mm(geometry))
        .unwrap_or_else(|_| MarkMargins::default());
    for mark in cover_marks::mark_segments_with_margins(geometry, settings, margins) {
        painter.line_segment([view.point(mark.a), view.point(mark.b)], stroke);
    }
}

fn draw_guides(painter: &egui::Painter, geometry: &CoverGeometry, view: &CoverView) {
    let full = view.rect(geometry.full_rect());
    painter.rect_stroke(
        full,
        0,
        Stroke::new(1.6, theme::TRIM_MARK),
        StrokeKind::Inside,
    );

    match geometry.style {
        CoverStyle::Softcover => {
            if geometry.bleed_mm > 0.0 {
                let trim = RectMm::new(
                    geometry.bleed_mm,
                    geometry.bleed_mm,
                    geometry.trim_width_mm * 2.0 + geometry.spine_width_mm,
                    geometry.trim_height_mm,
                );
                dashed_rect(painter, view.rect(trim), theme::TRIM_MARK, 4.0, 3.0);
            }
            for line in &geometry.score_lines {
                draw_line_mm(painter, view, line, theme::FOLD_MARK, 4.0, 3.0, 1.4);
            }
        }
        CoverStyle::Hardcover => {
            dashed_rect(
                painter,
                view.rect(geometry.case_rect),
                theme::ACCENT,
                5.0,
                3.0,
            );
            let miter = (geometry.turn_in_mm as f32 * view.scale * 0.45).clamp(4.0, 18.0);
            draw_corner_miters(painter, full, miter, theme::TRIM_MARK);
            for board in &geometry.boards {
                dashed_rect(painter, view.rect(*board), theme::ACCENT, 5.0, 3.0);
            }
            if let Some(strip) = geometry.spine_strip {
                dashed_rect(painter, view.rect(strip), theme::ACCENT, 5.0, 3.0);
            }
            for line in &geometry.hinge_lines {
                draw_line_mm(painter, view, line, theme::FOLD_MARK, 4.0, 3.0, 1.5);
            }
            if let Some(gesso) = geometry.gesso_panel {
                let rect = view.rect(gesso);
                painter.rect_filled(rect, 2, Color32::from_rgba_unmultiplied(160, 140, 255, 24));
                dashed_rect(painter, rect, theme::VIOLET, 4.0, 3.0);
                draw_label(painter, rect.center(), "GESSO PANEL", theme::VIOLET, 8.0);
            }
        }
    }
}

fn draw_panel_labels(
    app: &FolioFoldApp,
    painter: &egui::Painter,
    geometry: &CoverGeometry,
    view: &CoverView,
    ink: Color32,
) {
    let back_rect = view.rect(geometry.back_panel);
    let front_rect = view.rect(geometry.front_panel);
    if app.cover.image(ArtSlot::Back).is_none() {
        draw_panel_label(
            painter,
            back_rect,
            "BACK",
            Some((geometry.back_panel.width, geometry.back_panel.height)),
            ink,
        );
    }
    if app.cover.image(ArtSlot::Front).is_none() {
        draw_panel_label(
            painter,
            front_rect,
            "FRONT",
            Some((geometry.front_panel.width, geometry.front_panel.height)),
            ink,
        );
    }
    draw_spine_placeholder(app, painter, geometry, view, ink);
}

fn draw_panel_label(
    painter: &egui::Painter,
    rect: Rect,
    label: &str,
    dimensions: Option<(f64, f64)>,
    ink: Color32,
) {
    let label_size = panel_label_size(rect.width());
    let center = rect.center();
    let clipped = painter.with_clip_rect(rect.shrink(1.0));
    if let Some((width_mm, height_mm)) = dimensions {
        let subtitle_text = panel_dimension_label(width_mm, height_mm);
        let mut subtitle_size = (label_size * 0.42).clamp(8.0, 11.0);
        let subtitle = clipped.layout_no_wrap(
            subtitle_text.clone(),
            FontId::proportional(subtitle_size),
            ink,
        );
        let max_width = rect.width() * 0.90;
        if subtitle.size().x > max_width {
            subtitle_size = (subtitle_size * max_width / subtitle.size().x).max(6.0);
            let fitted = clipped.layout_no_wrap(
                subtitle_text.clone(),
                FontId::proportional(subtitle_size),
                ink,
            );
            if fitted.size().x > rect.width() * 0.95 {
                return;
            }
        }
        draw_label(
            &clipped,
            center + Vec2::new(0.0, label_size * 0.55),
            &subtitle_text,
            ink,
            subtitle_size,
        );
        draw_label(
            &clipped,
            center - Vec2::new(0.0, subtitle_size * 0.8),
            label,
            ink,
            label_size,
        );
    } else {
        draw_label(&clipped, center, label, ink, label_size);
    }
}

fn draw_spine_placeholder(
    app: &FolioFoldApp,
    painter: &egui::Painter,
    geometry: &CoverGeometry,
    view: &CoverView,
    ink: Color32,
) {
    if !app.cover.artwork.spine_text.text.trim().is_empty() {
        return;
    }
    let rect = view.rect(geometry.spine_panel);
    match spine_label_mode(rect.width()) {
        SpineLabelMode::Hidden => {}
        SpineLabelMode::Horizontal => {
            let mut size = (rect.width() * 0.28).clamp(9.0, 16.0);
            let max_width = rect.width() * 0.85;
            let mut galley =
                painter.layout_no_wrap("SPINE".to_string(), FontId::proportional(size), ink);
            if galley.size().x > max_width {
                size = (size * max_width / galley.size().x).max(6.0);
                galley =
                    painter.layout_no_wrap("SPINE".to_string(), FontId::proportional(size), ink);
            }
            if size < 6.0 || galley.size().x > rect.width() * 0.95 {
                return;
            }
            painter.galley(rect.center() - galley.size() * 0.5, galley, ink);
        }
        SpineLabelMode::Rotated => {
            let mut size = (rect.width() * 0.65).clamp(5.0, 12.0);
            let max_width = rect.width() * 0.85;
            let mut galley =
                painter.layout_no_wrap("SPINE".to_string(), FontId::proportional(size), ink);
            if galley.size().y > max_width {
                size = (size * max_width / galley.size().y).max(4.0);
                galley =
                    painter.layout_no_wrap("SPINE".to_string(), FontId::proportional(size), ink);
            }
            if size < 4.0 || galley.size().y > rect.width() * 0.95 {
                return;
            }
            let shape = egui::epaint::TextShape::new(rect.center(), galley, ink)
                .with_angle_and_anchor(-std::f32::consts::FRAC_PI_2, Align2::CENTER_CENTER);
            painter.with_clip_rect(rect).add(shape);
        }
    }
}

fn draw_line_mm(
    painter: &egui::Painter,
    view: &CoverView,
    line: &crate::cover_calc::LineMm,
    color: Color32,
    dash: f32,
    gap: f32,
    width: f32,
) {
    if line.kind == LineKind::Cut {
        return;
    }
    dashed_line(
        painter,
        view.point(line.a),
        view.point(line.b),
        dash,
        gap,
        Stroke::new(width, color),
    );
}

fn draw_spine_text_preview(
    app: &FolioFoldApp,
    painter: &egui::Painter,
    geometry: &CoverGeometry,
    view: &CoverView,
) {
    let style = &app.cover.artwork.spine_text;
    let text = style.text.trim();
    if text.is_empty() {
        return;
    }
    let panel = view.rect(geometry.spine_panel);
    if panel.width() < 3.0 || panel.height() < 3.0 {
        return;
    }
    let mut font_px = (style.size_mm as f32 * view.scale).clamp(5.0, 220.0);
    let color = Color32::from_rgb(style.color[0], style.color[1], style.color[2]);
    let spine_font = |size: f32| FontId::new(size, egui::FontFamily::Name(SPINE_FONT_NAME.into()));
    let mut galley = painter.layout_no_wrap(text.to_string(), spine_font(font_px), color);
    let padding = style.padding_mm as f32 * view.scale;
    let available_width = (panel.width() * 0.92).max(1.0);
    let available_height = (panel.height() - padding * 2.0).max(1.0);
    let mut text_size = galley.size();
    let fit = (available_width / text_size.y.max(1.0))
        .min(available_height / text_size.x.max(1.0))
        .min(1.0);
    if fit < 1.0 {
        font_px = (font_px * fit).max(4.0);
        galley = painter.layout_no_wrap(text.to_string(), spine_font(font_px), color);
        text_size = galley.size();
    }
    let visual_height = text_size.x;
    let center_y = match style.alignment {
        SpineTextAlign::Start => panel.top() + padding + visual_height * 0.5,
        SpineTextAlign::Center => panel.center().y,
        SpineTextAlign::End => panel.bottom() - padding - visual_height * 0.5,
    };
    let angle = match style.direction {
        SpineTextDirection::BottomToTop => -std::f32::consts::FRAC_PI_2,
        SpineTextDirection::TopToBottom => std::f32::consts::FRAC_PI_2,
    };
    let shape = egui::epaint::TextShape::new(Pos2::new(panel.center().x, center_y), galley, color)
        .with_angle_and_anchor(angle, Align2::CENTER_CENTER);
    painter.with_clip_rect(panel).add(shape);
}

fn draw_dimensions(
    painter: &egui::Painter,
    geometry: &CoverGeometry,
    view: &CoverView,
    paper: &Rect,
) {
    let full = *paper;
    dimension_h(
        painter,
        full.left(),
        full.right(),
        full.top() - 14.0,
        &format!("{:.1} mm", geometry.full_width_mm),
        theme::TRIM_MARK,
    );
    dimension_v(
        painter,
        full.top(),
        full.bottom(),
        full.left() - 22.0,
        &format!("{:.1} mm", geometry.full_height_mm),
        theme::TRIM_MARK,
    );
    let spine = view.rect(geometry.spine_panel);
    dimension_h(
        painter,
        spine.left(),
        spine.right(),
        full.bottom() + 16.0,
        &format!("SPINE {:.2}", geometry.spine_width_mm),
        theme::FOLD_MARK,
    );
    match geometry.style {
        CoverStyle::Softcover => {
            let trim = view.rect(RectMm::new(
                geometry.bleed_mm,
                geometry.bleed_mm,
                geometry.trim_width_mm * 2.0 + geometry.spine_width_mm,
                geometry.trim_height_mm,
            ));
            dimension_h(
                painter,
                trim.left(),
                trim.right(),
                full.top() + 15.0,
                &format!(
                    "TRIM {:.1} × {:.1}",
                    geometry.trim_width_mm, geometry.trim_height_mm
                ),
                theme::TRIM_MARK,
            );
        }
        CoverStyle::Hardcover => {
            dimension_h(
                painter,
                full.left(),
                view.rect(geometry.case_rect).left(),
                full.bottom() + 16.0,
                &format!("TURN-IN {:.1}", geometry.turn_in_mm),
                theme::TRIM_MARK,
            );
            draw_label(
                painter,
                Pos2::new(spine.center().x, full.bottom() + 34.0),
                &format!("HINGE {:.1}", geometry.hinge_gap_mm),
                theme::FOLD_MARK,
                7.5,
            );
        }
    }
}

fn dimension_h(painter: &egui::Painter, x0: f32, x1: f32, y: f32, label: &str, color: Color32) {
    if (x1 - x0).abs() < 6.0 {
        return;
    }
    let stroke = Stroke::new(0.8, color);
    painter.line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], stroke);
    for x in [x0, x1] {
        painter.line_segment([Pos2::new(x, y - 4.0), Pos2::new(x, y + 4.0)], stroke);
    }
    callout_label(painter, Pos2::new((x0 + x1) * 0.5, y - 10.0), label, color);
}

fn dimension_v(painter: &egui::Painter, y0: f32, y1: f32, x: f32, label: &str, color: Color32) {
    if (y1 - y0).abs() < 6.0 {
        return;
    }
    let stroke = Stroke::new(0.8, color);
    painter.line_segment([Pos2::new(x, y0), Pos2::new(x, y1)], stroke);
    for y in [y0, y1] {
        painter.line_segment([Pos2::new(x - 4.0, y), Pos2::new(x + 4.0, y)], stroke);
    }
    callout_label(painter, Pos2::new(x - 24.0, (y0 + y1) * 0.5), label, color);
}

fn callout_label(painter: &egui::Painter, position: Pos2, label: &str, color: Color32) {
    let galley = painter.layout_no_wrap(label.to_string(), FontId::monospace(8.0), color);
    let rect = Rect::from_center_size(position, galley.size() + Vec2::new(8.0, 4.0));
    painter.rect_filled(rect, 4, Color32::from_rgba_unmultiplied(9, 12, 18, 225));
    painter.rect_stroke(rect, 4, Stroke::new(0.7, color), StrokeKind::Inside);
    painter.galley(rect.min + Vec2::new(4.0, 2.0), galley, color);
}

fn draw_label(painter: &egui::Painter, position: Pos2, label: &str, color: Color32, size: f32) {
    painter.text(
        position,
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(size),
        color,
    );
}

fn draw_corner_miters(painter: &egui::Painter, rect: Rect, length: f32, color: Color32) {
    let stroke = Stroke::new(1.0, color);
    for (corner, dx, dy) in [
        (rect.left_top(), 1.0, 1.0),
        (rect.right_top(), -1.0, 1.0),
        (rect.right_bottom(), -1.0, -1.0),
        (rect.left_bottom(), 1.0, -1.0),
    ] {
        painter.line_segment(
            [
                corner,
                Pos2::new(corner.x + dx * length, corner.y + dy * length),
            ],
            stroke,
        );
    }
}

fn dashed_rect(painter: &egui::Painter, rect: Rect, color: Color32, dash: f32, gap: f32) {
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    for index in 0..4 {
        dashed_line(
            painter,
            corners[index],
            corners[(index + 1) % 4],
            dash,
            gap,
            Stroke::new(1.0, color),
        );
    }
}

fn dashed_line(painter: &egui::Painter, a: Pos2, b: Pos2, dash: f32, gap: f32, stroke: Stroke) {
    let vector = b - a;
    let length = vector.length();
    if length <= 0.01 {
        return;
    }
    let direction = vector / length;
    let mut position = 0.0;
    while position < length {
        let end = (position + dash).min(length);
        painter.line_segment([a + direction * position, a + direction * end], stroke);
        position += dash + gap;
    }
}

fn draw_legend(painter: &egui::Painter, canvas: &Rect) {
    let x = canvas.left() + 16.0;
    let mut y = canvas.bottom() - 54.0;
    for (color, label, dashed) in [
        (theme::TRIM_MARK, "cut", false),
        (theme::FOLD_MARK, "score / hinge", true),
        (theme::ACCENT, "board guide", true),
        (theme::VIOLET, "gesso", true),
    ] {
        let start = Pos2::new(x, y);
        let end = Pos2::new(x + 20.0, y);
        if dashed {
            dashed_line(painter, start, end, 5.0, 3.0, Stroke::new(1.2, color));
        } else {
            painter.line_segment([start, end], Stroke::new(1.4, color));
        }
        painter.text(
            Pos2::new(x + 26.0, y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(7.5),
            theme::FAINT,
        );
        y += 11.0;
    }
}

fn draw_view_label(painter: &egui::Painter, canvas: &Rect, zoom: f32) {
    painter.text(
        Pos2::new(canvas.right() - 14.0, canvas.bottom() - 14.0),
        Align2::RIGHT_BOTTOM,
        format!("VIEW {:.0}% · ALL SIZES MM", zoom * 100.0),
        FontId::monospace(7.5),
        theme::FAINT,
    );
}

fn draw_busy(painter: &egui::Painter, canvas: &Rect, app: &FolioFoldApp) {
    if !app.cover.is_busy() {
        return;
    }
    let rect = Rect::from_center_size(canvas.center(), Vec2::new(290.0, 66.0));
    painter.rect_filled(rect, 10, Color32::from_rgba_unmultiplied(9, 13, 20, 235));
    painter.rect_stroke(
        rect,
        10,
        Stroke::new(1.0, theme::ACCENT_DIM),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center() + Vec2::new(0.0, -9.0),
        Align2::CENTER_CENTER,
        if app.cover.exporting {
            "Rendering cover export…"
        } else {
            "Loading cover art…"
        },
        FontId::proportional(12.0),
        theme::TEXT,
    );
    painter.text(
        rect.center() + Vec2::new(0.0, 13.0),
        Align2::CENTER_CENTER,
        "The preview returns when the worker finishes",
        FontId::proportional(8.5),
        theme::FAINT,
    );
}

fn draw_error(painter: &egui::Painter, canvas: Rect, error: &str) {
    let rect = Rect::from_center_size(canvas.center(), Vec2::new(430.0, 104.0));
    painter.rect_filled(rect, 10, Color32::from_rgba_unmultiplied(30, 16, 22, 240));
    painter.rect_stroke(rect, 10, Stroke::new(1.0, theme::ERROR), StrokeKind::Inside);
    painter.text(
        rect.center() + Vec2::new(0.0, -20.0),
        Align2::CENTER_CENTER,
        "COVER GEOMETRY ERROR",
        FontId::proportional(12.0),
        theme::ERROR,
    );
    painter.text(
        rect.center() + Vec2::new(0.0, 8.0),
        Align2::CENTER_CENTER,
        error,
        FontId::proportional(9.0),
        theme::TEXT,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_label_size_is_proportional_and_clamped() {
        assert_eq!(panel_label_size(100.0), 13.0);
        assert_eq!(panel_label_size(200.0), 17.0);
        assert_eq!(panel_label_size(400.0), 26.0);
    }

    #[test]
    fn spine_label_uses_the_requested_width_threshold() {
        assert_eq!(spine_label_mode(3.9), SpineLabelMode::Hidden);
        assert_eq!(spine_label_mode(35.9), SpineLabelMode::Rotated);
        assert_eq!(spine_label_mode(36.0), SpineLabelMode::Horizontal);
        assert_eq!(spine_label_mode(120.0), SpineLabelMode::Horizontal);
    }

    #[test]
    fn panel_label_ink_uses_a_light_fallback_for_dark_cloth() {
        assert_eq!(
            panel_label_ink(CoverStyle::Softcover, [239, 236, 227]),
            PANEL_LABEL_INK
        );
        assert_eq!(
            panel_label_ink(CoverStyle::Hardcover, [239, 236, 227]),
            PANEL_LABEL_INK
        );
        assert_eq!(
            panel_label_ink(CoverStyle::Hardcover, [40, 52, 64]),
            PANEL_LABEL_INK_LIGHT
        );
    }

    #[test]
    fn panel_dimension_label_uses_one_decimal_place() {
        assert_eq!(panel_dimension_label(148.0, 210.0), "148.0 × 210.0 mm");
        assert_eq!(panel_dimension_label(143.0, 217.0), "143.0 × 217.0 mm");
    }
}
