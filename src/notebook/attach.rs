//! Attachments on an entry: picked in an async file dialog (so the window
//! never freezes), copied beside the lab, shown as thumbnails or opened with
//! the system.

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use egui::{TextureHandle, Ui};
use severo_core::attachments;

use crate::lab::Id;
use crate::notebook::model::Note;
use crate::theme::{self, SP_SM};
use crate::ui_state::UiState;
use crate::widgets;

const THUMB: u32 = 160;

/// Never saved.
#[derive(Default)]
pub struct State {
    /// The dialog in flight and the entry it will attach to.
    pending: Option<(Id, Receiver<Vec<PathBuf>>)>,
    thumbs: HashMap<PathBuf, Option<TextureHandle>>,
    error: Option<String>,
}

impl State {
    pub fn modal_open(&self) -> bool {
        self.pending.is_some()
    }
}

struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// Runs a future to completion on this thread; enough for the file dialog.
fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut cx = Context::from_waker(&waker);
    loop {
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(out) => return out,
            Poll::Pending => thread::park(),
        }
    }
}

fn pick(ctx: &egui::Context) -> Receiver<Vec<PathBuf>> {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    thread::spawn(move || {
        let files = block_on(rfd::AsyncFileDialog::new().pick_files()).unwrap_or_default();
        let _ = tx.send(files.iter().map(|f| f.path().to_path_buf()).collect());
        ctx.request_repaint();
    });
    rx
}

/// Hands picked files to the entry they were asked for.
pub fn collect(
    lab: &mut crate::lab::Lab,
    st: &mut UiState,
    store: Option<&Path>,
    dirty: &mut bool,
) {
    let Some((id, rx)) = &st.notebook.attach.pending else {
        return;
    };
    let id = *id;
    let Ok(files) = rx.try_recv() else { return };
    st.notebook.attach.pending = None;
    let (Some(store), Some(note)) = (store, lab.notebook.iter_mut().find(|n| n.id == id)) else {
        return;
    };
    for file in files {
        match attachments::import(store, &file) {
            Ok(a) => {
                note.attachments.push(a);
                *dirty = true;
            }
            Err(e) => st.notebook.attach.error = Some(e),
        }
    }
}

fn open_with_system(ctx: &egui::Context, path: &Path) {
    let mut url = String::from("file://");
    for c in path.to_string_lossy().chars() {
        match c {
            ' ' | '%' | '#' | '?' => url.push_str(&format!("%{:02X}", c as u32)),
            _ => url.push(c),
        }
    }
    ctx.open_url(egui::OpenUrl::new_tab(url));
}

fn thumbnail(ctx: &egui::Context, path: &Path) -> Option<TextureHandle> {
    let img = image::open(path).ok()?.thumbnail(THUMB, THUMB).to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(path.to_string_lossy(), color, egui::TextureOptions::LINEAR))
}

/// The attachments list with its "Attach files" button. Returns whether the
/// entry changed.
pub fn section(ui: &mut Ui, note: &mut Note, st: &mut UiState, store: Option<&Path>) -> bool {
    let mut changed = false;
    widgets::section(ui, "Attachments");
    let busy = st.notebook.attach.pending.is_some();
    let a = &mut st.notebook.attach;
    ui.horizontal(|ui| {
        let button = ui.add_enabled(
            store.is_some() && !busy,
            egui::Button::new("Attach files…").min_size(egui::vec2(0.0, 28.0)),
        );
        if button.clicked() {
            a.pending = Some((note.id, pick(ui.ctx())));
            a.error = None;
        }
        if store.is_none() {
            widgets::caption(ui, "Attachments are off in the example lab.");
        }
    });
    if let Some(error) = &a.error {
        widgets::small(ui, error.clone(), theme::palette(ui).bad);
    }
    let mut remove = None;
    for (i, attachment) in note.attachments.iter().enumerate() {
        let path = store.and_then(|dir| attachments::path(dir, attachment));
        ui.horizontal(|ui| {
            let texture = path
                .as_ref()
                .filter(|_| attachments::is_image(attachment))
                .and_then(|p| {
                    a.thumbs
                        .entry(p.clone())
                        .or_insert_with(|| thumbnail(ui.ctx(), p))
                        .clone()
                });
            if let Some(t) = texture {
                ui.add(egui::Image::new(&t).max_size(egui::vec2(64.0, 64.0)));
            }
            if ui
                .add_enabled(path.is_some(), egui::Link::new(&attachment.name))
                .clicked()
                && let Some(p) = &path
            {
                open_with_system(ui.ctx(), p);
            }
            if ui
                .add(egui::Button::new("Remove").min_size(egui::vec2(0.0, 28.0)))
                .clicked()
            {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        note.attachments.remove(i);
        changed = true;
    }
    if !note.attachments.is_empty() {
        ui.add_space(SP_SM);
        widgets::caption(
            ui,
            "Removing an attachment keeps its file in the attachments folder. Backups hold the lab data only, not these files.",
        );
    }
    changed
}
