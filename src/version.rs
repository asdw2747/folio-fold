//! Release version and X-Men character codename metadata.
//!
//! FolioFold uses Debian-style release codenames drawn from X-Men characters.
//! The roadmap begins with **Cyclops** for v1.3.4 and leads up to
//! **Wolverine** for the v2.0.0 release.

/// X-Men character release codename for this release.
///
/// X-Men character release roadmap: starts with `"Cyclops"` at v1.3.4 and
/// leads up to `"Wolverine"` for v2.0.0.
pub const RELEASE_CODENAME: &str = "Cyclops";

/// The codename reserved for the v2.0.0 release.
pub const FINAL_CODENAME: &str = "Wolverine";

/// Subtle bookbinding and X-Men quotes cycled by the version pill.
pub const EASTER_EGG_QUOTES: [&str; 5] = [
    "Optic-blast precision for signature imposition and cover blueprints.",
    "Every spine, hinge, and trim mark aligned to the millimeter.",
    "Saving 'Wolverine' for v2.0.0!",
    "One clean signature at a time — no mutant powers required.",
    "Cyclops approves this trim line.",
];

/// Version pill text, for example `v1.3.4 "Cyclops"`.
pub fn version_badge() -> String {
    format!("v{} \"{}\"", env!("CARGO_PKG_VERSION"), RELEASE_CODENAME)
}

/// Full CLI version line, for example `FolioFold v1.3.4 "Cyclops"`.
pub fn version_line() -> String {
    format!("FolioFold {}", version_badge())
}

/// Return the next quote index, wrapping at the end of the table.
pub fn next_quote_index(current: usize) -> usize {
    (current + 1) % EASTER_EGG_QUOTES.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_codename_is_cyclops() {
        assert_eq!(RELEASE_CODENAME, "Cyclops");
        assert_eq!(FINAL_CODENAME, "Wolverine");
    }

    #[test]
    fn version_strings_include_package_version_and_codename() {
        assert_eq!(
            version_badge(),
            format!("v{} \"Cyclops\"", env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(
            version_line(),
            format!("FolioFold v{} \"Cyclops\"", env!("CARGO_PKG_VERSION"))
        );
    }

    #[test]
    fn easter_egg_quotes_cover_binding_and_wolverine() {
        assert!(EASTER_EGG_QUOTES.len() >= 3);
        assert!(EASTER_EGG_QUOTES
            .iter()
            .any(|quote| quote.contains("Optic-blast")));
        assert!(EASTER_EGG_QUOTES
            .iter()
            .any(|quote| quote.contains("Wolverine")));
    }

    #[test]
    fn quote_cycle_wraps_without_out_of_bounds() {
        let last = EASTER_EGG_QUOTES.len() - 1;
        assert_eq!(next_quote_index(0), 1);
        assert_eq!(next_quote_index(last), 0);
    }
}
