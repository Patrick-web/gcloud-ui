//! What is called differently on each system: keys, the file browser, the computer itself.

/// The Mac text on a Mac, the other one elsewhere.
pub const fn on_mac(mac: &'static str, other: &'static str) -> &'static str {
    if cfg!(target_os = "macos") { mac } else { other }
}

/// "Show in Finder", by the name of this system's file browser.
pub const REVEAL: &str = if cfg!(target_os = "macos") {
    "Show in Finder"
} else if cfg!(windows) {
    "Show in Explorer"
} else {
    "Show in folder"
};

/// How the app speaks of the machine it runs on.
pub const HERE: &str = on_mac("this Mac", "this computer");
