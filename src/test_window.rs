//! A whole app window driven from a test.

use std::path::{Path, PathBuf};
use std::time::Duration;

use egui::accesskit::Role;
use egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{By, Queryable};

use crate::app::LabTools;

pub(crate) type H<'a> = Harness<'a, LabTools>;

pub(crate) fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("labtools-session-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir.join("lab.json")
}

pub(crate) fn app_at(path: &Path) -> LabTools {
    LabTools::for_test(path, false)
}

/// A window of `size` on the lab at `path`.
pub(crate) fn open_sized(path: PathBuf, size: egui::Vec2) -> H<'static> {
    let app = app_at(&path);
    let mut h = Harness::builder()
        .with_size(size)
        .build_ui_state(move |ui, app: &mut LabTools| app.ui_root(ui), app);
    h.run_steps(4);
    h
}

pub(crate) fn open(path: PathBuf) -> H<'static> {
    open_sized(path, vec2(1400.0, 1000.0))
}

/// A window with no data file behind it: nothing here is saved.
pub(crate) fn headless() -> H<'static> {
    // One per window: a shared path would open all but one read-only.
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let unused = scratch(&format!("unused-{n}"));
    let mut h = Harness::builder()
        .with_size(vec2(1400.0, 1000.0))
        .build_ui_state(
            move |ui, app: &mut LabTools| app.ui_root(ui),
            app_at(&unused),
        );
    h.run_steps(4);
    h
}

pub(crate) fn exists(h: &H<'_>, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

pub(crate) fn click(h: &mut H<'_>, label: &str, nth: usize) {
    {
        let nodes: Vec<_> = h.get_all_by_label(label).collect();
        assert!(
            nodes.len() > nth,
            "expected a {nth}-indexed widget labelled {label:?}, found {}",
            nodes.len()
        );
        nodes[nth].click();
    }
    h.run_steps(3);
}

pub(crate) fn is_editable(node: &egui_kittest::kittest::AccessKitNode<'_>) -> bool {
    matches!(node.role(), Role::TextInput | Role::MultilineTextInput)
}

pub(crate) fn inputs(h: &H<'_>) -> usize {
    h.get_all(By::new().predicate(is_editable)).count()
}

pub(crate) fn type_into(h: &mut H<'_>, index: usize, text: &str) {
    {
        let nodes: Vec<_> = h.get_all(By::new().predicate(is_editable)).collect();
        assert!(
            nodes.len() > index,
            "expected text input #{index}, only {} on screen",
            nodes.len()
        );
        nodes[index].focus();
        nodes[index].type_text(text);
    }
    h.run_steps(3);
}

pub(crate) fn keys(h: &mut H<'_>, key: Key) {
    h.key_press_modifiers(Modifiers::COMMAND, key);
    h.run_steps(3);
}

pub(crate) fn keys_plain(h: &mut H<'_>, key: Key) {
    h.key_press(key);
    h.run_steps(3);
}

pub(crate) fn settle(h: &mut H<'_>) {
    std::thread::sleep(Duration::from_millis(1100));
    h.run_steps(2);
}

/// A window on the example lab, which has no file.
pub(crate) fn demo_window() -> H<'static> {
    let app = LabTools::for_test(&scratch("demo"), true);
    let mut h = Harness::builder()
        .with_size(vec2(1400.0, 1000.0))
        .build_ui_state(|ui, app: &mut LabTools| app.ui_root(ui), app);
    h.run_steps(4);
    h
}
