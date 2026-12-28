//! Settings' own name on the session bus, `io.github.licorice_plugins.DesktopSettings`. The
//! running Settings owns it; a second `settings <page>` asks it to show the
//! page instead of opening another window.

use async_channel::Sender;
use zbus::proxy;

pub const NAME: &str = "io.github.licorice_plugins.DesktopSettings";
pub const PATH: &str = "/io/github/licorice_plugins/DesktopSettings";

/// A page the running Settings is asked to show, or none for the window as
/// it is, with the activation token to raise the window with.
pub type Open = (String, String);

/// `io.github.licorice_plugins.DesktopSettings1` on Settings' bus name.
pub struct Opener(pub Sender<Open>);

#[zbus::interface(name = "io.github.licorice_plugins.DesktopSettings1")]
impl Opener {
    async fn open(&self, page: String, activation_token: String) -> zbus::fdo::Result<()> {
        // Closed only once the app is quitting: the one that asks then
        // starts in its place.
        self.0
            .send((page, activation_token))
            .await
            .map_err(|_| zbus::fdo::Error::Failed("Settings is ending".into()))
    }
}

#[proxy(
    interface = "io.github.licorice_plugins.DesktopSettings1",
    default_service = "io.github.licorice_plugins.DesktopSettings",
    default_path = "/io/github/licorice_plugins/DesktopSettings"
)]
pub trait Instance {
    /// Shows the page `page` (its id, as `wifi`), or the window as it is when
    /// `page` is empty, and raises the window with `activation_token` (an
    /// xdg-activation token; empty when there is none).
    fn open(&self, page: &str, activation_token: &str) -> zbus::Result<()>;
}
