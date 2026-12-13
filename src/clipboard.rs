//! Clipboard access shared by the native paste fallback and the Typeset
//! editor toolbar.
//!
//! egui-winit normally turns the platform clipboard into `Event::Paste` when
//! eframe's `clipboard` feature is enabled. Some Wayland and X11 sessions do
//! not deliver that event reliably, so the app also reads the clipboard
//! directly and synthesizes the same egui event. The command-line fallbacks
//! are deliberately best-effort and short-lived.

#[cfg(target_os = "linux")]
use std::process::Command;

use eframe::egui;

const MAX_CLIPBOARD_BYTES: usize = 16 * 1024 * 1024;

/// Read text from the desktop clipboard.
pub fn read_text() -> Option<String> {
    if let Some(text) = read_with_arboard() {
        return Some(text);
    }
    #[cfg(target_os = "linux")]
    if let Some(text) = read_linux_fallback() {
        return Some(text);
    }
    None
}

/// Inject `Event::Paste` when the windowing backend missed a Ctrl+V or
/// Shift+Insert paste. This must run before any widgets are built so the
/// focused `TextEdit` sees the event in the same frame.
pub fn synthesize_paste_event(ctx: &egui::Context) {
    synthesize_paste_event_with(ctx, read_text);
}

fn synthesize_paste_event_with(
    ctx: &egui::Context,
    read_clipboard: impl FnOnce() -> Option<String>,
) {
    let (shortcut, has_paste) = ctx.input(|input| {
        let shortcut = input.events.iter().any(|event| match event {
            egui::Event::Key {
                key: egui::Key::V,
                pressed: true,
                modifiers,
                ..
            } => (modifiers.command || modifiers.ctrl) && !modifiers.alt,
            egui::Event::Key {
                key: egui::Key::Insert,
                pressed: true,
                modifiers,
                ..
            } => modifiers.shift && !modifiers.alt,
            _ => false,
        });
        let has_paste = input
            .events
            .iter()
            .any(|event| matches!(event, egui::Event::Paste(_)));
        (shortcut, has_paste)
    });
    if !shortcut || has_paste {
        return;
    }
    if ctx.memory(|memory| memory.focused().is_none()) {
        return;
    }
    let Some(text) = read_clipboard() else {
        return;
    };
    ctx.input_mut(|input| input.events.push(egui::Event::Paste(text)));
    ctx.request_repaint();
}

fn read_with_arboard() -> Option<String> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    clipboard.get_text().ok().and_then(bound_text)
}

fn bound_text(text: String) -> Option<String> {
    if text.is_empty() {
        return None;
    }
    if text.len() <= MAX_CLIPBOARD_BYTES {
        return Some(text);
    }
    let mut end = MAX_CLIPBOARD_BYTES;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    if end == 0 {
        None
    } else {
        let mut text = text;
        text.truncate(end);
        Some(text)
    }
}

#[cfg(target_os = "linux")]
fn read_linux_fallback() -> Option<String> {
    let mut candidates: Vec<(&str, &[&str])> = Vec::new();
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        candidates.push(("wl-paste", &["--no-newline"]));
    }
    if std::env::var_os("DISPLAY").is_some() {
        candidates.push(("xclip", &["-o", "-selection", "clipboard"]));
        candidates.push(("xsel", &["--clipboard", "--output"]));
    }
    // If the environment is incomplete, still try the Wayland helper first;
    // it fails quickly when there is no compositor.
    if candidates.is_empty() {
        candidates.push(("wl-paste", &["--no-newline"]));
    }
    for (program, args) in candidates {
        if let Some(text) = run_clipboard_command(program, args) {
            return Some(text);
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn run_clipboard_command(program: &str, args: &[&str]) -> Option<String> {
    // Keep a missing clipboard from hanging the UI thread. `timeout` is part
    // of coreutils on the supported Linux distributions; if it is unavailable,
    // fall back to running the helper directly.
    let output = match Command::new("timeout")
        .arg("1")
        .arg(program)
        .args(args)
        .output()
    {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Command::new(program).args(args).output().ok()?
        }
        Err(_) => return None,
    };
    if !output.status.success() || output.stdout.is_empty() {
        return None;
    }
    bound_text(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_text_is_bounded_at_a_char_boundary() {
        let text = "a".repeat(MAX_CLIPBOARD_BYTES + 4);
        let bounded = bound_text(text).expect("bounded text");
        assert!(bounded.len() <= MAX_CLIPBOARD_BYTES);
        assert!(bounded.is_char_boundary(bounded.len()));
    }

    #[test]
    fn empty_clipboard_is_rejected() {
        assert!(bound_text(String::new()).is_none());
    }

    #[test]
    fn synthetic_paste_event_reaches_the_focused_editor() {
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::Key {
            key: egui::Key::V,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers {
                ctrl: true,
                command: true,
                ..Default::default()
            },
        });
        let mut output = ctx.run_ui(raw, |ui| {
            let id = egui::Id::unique(42_u64);
            ui.ctx().memory_mut(|memory| memory.request_focus(id));
            synthesize_paste_event_with(ui.ctx(), || Some("pasted".to_string()));
            let events = ui.ctx().input(|input| input.events.clone());
            assert!(events
                .iter()
                .any(|event| matches!(event, egui::Event::Paste(text) if text == "pasted")));
        });
        output.textures_delta.clear();
    }
}
