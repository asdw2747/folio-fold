//! Headless cover export harness:
//!
//! ```text
//! cargo run --example cover -- /tmp/folio-cover hardcover
//! ```

use std::path::PathBuf;

use folio_fold::cover_art::CoverArtwork;
use folio_fold::cover_calc::{CoverSettings, CoverStyle, TemplateSheet};
use folio_fold::cover_export::{export_print_pdf, export_print_png, export_template_pdf};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let directory = PathBuf::from(arguments.first().cloned().unwrap_or_else(|| {
        std::env::temp_dir()
            .join("folio-fold-cover-example")
            .display()
            .to_string()
    }));
    let style = match arguments.get(1).map(String::as_str).unwrap_or("softcover") {
        "hardcover" | "case" => CoverStyle::Hardcover,
        _ => CoverStyle::Softcover,
    };
    let settings = CoverSettings {
        style,
        template_sheet: TemplateSheet::TabloidLandscape,
        ..CoverSettings::default()
    };
    let geometry = match settings.build_geometry() {
        Ok(geometry) => geometry,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };
    let artwork = CoverArtwork {
        background: [239, 236, 227],
        ..CoverArtwork::default()
    };
    std::fs::create_dir_all(&directory).expect("create output directory");
    let template = directory.join("cover-template.pdf");
    let print = directory.join("cover-print.pdf");
    let png = directory.join("cover-300dpi.png");
    for result in [
        export_template_pdf(&geometry, &settings, &template),
        export_print_pdf(&geometry, &artwork, &settings, &print),
        export_print_png(&geometry, &artwork, &png),
    ] {
        match result {
            Ok(report) => println!(
                "{} · {} page(s) · {} bytes{}",
                report.path.display(),
                report.pages,
                report.bytes,
                report
                    .pixel_size
                    .map(|(width, height)| format!(" · {width} × {height} px"))
                    .unwrap_or_default()
            ),
            Err(error) => {
                eprintln!("{error:#}");
                std::process::exit(1);
            }
        }
    }
}
