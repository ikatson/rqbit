//! Handling of `magnet:` links that the OS asks the app to open, e.g. when the user clicks one in
//! a browser.
//!
//! A link can arrive before the frontend is loaded (if the click is what launched the app), so
//! links are queued here until the frontend asks for them.

use parking_lot::Mutex;
use tauri::{AppHandle, Emitter, Manager, Url};
use tauri_plugin_deep_link::DeepLinkExt;
use tracing::{info, warn};

/// Tells the frontend that there are new links to fetch with [`take_pending_magnets`].
const MAGNETS_PENDING_EVENT: &str = "magnets-pending";

#[derive(Default)]
pub struct PendingMagnets(Mutex<Vec<String>>);

impl PendingMagnets {
    /// Returns true if there was anything new to queue.
    fn push(&self, urls: &[Url]) -> bool {
        let mut pending = self.0.lock();
        let len_before = pending.len();
        for url in urls.iter().filter(|url| url.scheme() == "magnet") {
            if !pending.iter().any(|p| p == url.as_str()) {
                pending.push(url.to_string());
            }
        }
        pending.len() > len_before
    }

    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock())
    }
}

/// Start collecting the links. Requires the deep-link plugin and [`PendingMagnets`] to be set up.
pub fn init(app: &AppHandle) {
    let handle = app.clone();
    app.deep_link()
        .on_open_url(move |event| on_open_urls(&handle, &event.urls()));

    // On Windows and Linux the link that launched the app is a command line argument, which the
    // plugin has parsed before we subscribed above.
    match app.deep_link().get_current() {
        Ok(urls) => on_open_urls(app, &urls.unwrap_or_default()),
        Err(e) => warn!("error getting the URL the app was launched with: {e:#}"),
    }
}

fn on_open_urls(app: &AppHandle, urls: &[Url]) {
    if !app.state::<PendingMagnets>().push(urls) {
        return;
    }
    info!("opening magnet link");
    if let Err(e) = app.emit(MAGNETS_PENDING_EVENT, ()) {
        warn!("error notifying the frontend about a magnet link: {e:#}");
    }
    focus_main_window(app);
}

pub fn focus_main_window(app: &AppHandle) {
    // The window doesn't exist yet if the app is still starting.
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if let Err(e) = window.unminimize().and_then(|_| window.set_focus()) {
        warn!("error focusing the main window: {e:#}");
    }
}

#[tauri::command]
pub fn take_pending_magnets(pending: tauri::State<'_, PendingMagnets>) -> Vec<String> {
    pending.take()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAGNET_1: &str = "magnet:?xt=urn:btih:cab507494d02ebb1178b38f2e9d7be299c86b862&dn=a+b&tr=http%3A%2F%2Ftracker%2Fannounce";
    const MAGNET_2: &str = "magnet:?xt=urn:btih:dd8255ecdc7ca55fb0bbf81323d87062db1f6d1c";

    fn urls(urls: &[&str]) -> Vec<Url> {
        urls.iter().map(|u| u.parse().unwrap()).collect()
    }

    #[test]
    fn queues_magnets_unmodified_until_taken() {
        let pending = PendingMagnets::default();
        assert!(pending.push(&urls(&[MAGNET_1])));
        assert!(pending.push(&urls(&[MAGNET_2])));
        assert_eq!(pending.take(), [MAGNET_1, MAGNET_2]);
        assert!(pending.take().is_empty());
    }

    #[test]
    fn ignores_duplicates_and_other_schemes() {
        let pending = PendingMagnets::default();
        assert!(!pending.push(&urls(&[
            "http://example.com/a.torrent",
            "file:///etc/passwd"
        ])));
        assert!(pending.push(&urls(&[MAGNET_1, MAGNET_1])));
        assert!(!pending.push(&urls(&[MAGNET_1])));
        assert_eq!(pending.take(), [MAGNET_1]);
    }
}
