//! `--snapshot`: render a few frames, write the window to a PNG and quit.

use std::path::PathBuf;

pub struct Snapshot {
    path: PathBuf,
    /// Frames to let pass first, so the layout has settled.
    frames_left: u32,
}

impl Snapshot {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            frames_left: 3,
        }
    }

    /// Called once per frame; empties `slot` when the screenshot is asked for.
    pub fn step(slot: &mut Option<Self>, ctx: &egui::Context) {
        let Some(snapshot) = slot else { return };
        if snapshot.frames_left > 0 {
            snapshot.frames_left -= 1;
            ctx.request_repaint();
            return;
        }
        let Some(Self { path, .. }) = slot.take() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let close_ctx = ctx.clone();
        ctx.request_screenshot(move |image| {
            let [width, height] = image.size;
            match image::save_buffer(
                &path,
                image.as_raw(),
                width as u32,
                height as u32,
                image::ExtendedColorType::Rgba8,
            ) {
                Ok(()) => eprintln!("snapshot written: {}", path.display()),
                Err(err) => eprintln!("snapshot failed: {err}"),
            }
            close_ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        });
    }
}
