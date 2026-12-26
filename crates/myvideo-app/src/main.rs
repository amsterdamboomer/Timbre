//! MyVideo — a video player with speaker-labeled subtitles.
//!
//! Binary entry point: sets up structured logging (console + rotating file),
//! then hands over to the egui app shell.

use anyhow::{Context, Result};
use myvideo_app::app::MyVideoApp;

fn main() -> Result<()> {
    init_logging().context("could not initialize logging")?;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1024.0, 640.0])
            .with_title(concat!("Timbre v", env!("CARGO_PKG_VERSION")))
            .with_drag_and_drop(true),
        ..Default::default()
    };

    eframe::run_native(
        "Timbre",
        options,
        Box::new(|cc| Ok(Box::new(MyVideoApp::new(cc)))),
    )
    .map_err(|e| anyhow::anyhow!("egui runtime error: {e}"))
}

/// Console + rotating log file under the user's log dir.
fn init_logging() -> Result<()> {
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;

    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));

    let log_dir = dirs::data_local_dir()
        .map(|d| d.join("MyVideo").join("logs"))
        .context("could not determine the local data directory")?;
    std::fs::create_dir_all(&log_dir)
        .with_context(|| format!("could not create {}", log_dir.display()))?;
    let appender = tracing_appender::rolling::daily(&log_dir, "myvideo.log");

    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(appender),
        )
        .try_init()
        .map_err(|e| anyhow::anyhow!("logging already initialized: {e}"))?;
    Ok(())
}
