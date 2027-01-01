//! What both programs ask the desktop for: dark or light, and keeping the screen on.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use ashpd::desktop::settings::{ColorScheme, Settings};
use futures_util::StreamExt;
use zbus::zvariant::OwnedObjectPath;

pub async fn follow_colors(is_dark: Arc<AtomicBool>) {
    let Ok(settings) = Settings::new().await else { return };
    let Ok(now) = settings.color_scheme().await else { return };
    let show = |scheme| is_dark.store(scheme == ColorScheme::PreferDark, Ordering::Relaxed);
    show(now);
    let Ok(changes) = settings.receive_color_scheme_changed().await else { return };
    let mut changes = std::pin::pin!(changes);
    while let Some(scheme) = changes.next().await {
        show(scheme);
    }
}

/// The screen must not lock while somebody helps.
pub struct Awake { bus: zbus::Connection, cookie: u32 }

const SAVER: (&str, &str, &str) = ("org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver", "org.freedesktop.ScreenSaver");

impl Awake {
    pub async fn start() -> zbus::Result<Self> {
        let bus = zbus::Connection::session().await?;
        let path = OwnedObjectPath::try_from(SAVER.1).map_err(zbus::Error::from)?;
        let cookie = bus.call_method(Some(SAVER.0), &path, Some(SAVER.2), "Inhibit", &("SelfRemote", crate::texts::running()))
            .await?.body().deserialize()?;
        Ok(Self { bus, cookie })
    }

    pub async fn stop(self) {
        let _ = self.bus.call_method(Some(SAVER.0), SAVER.1, Some(SAVER.2), "UnInhibit", &self.cookie).await;
    }
}
