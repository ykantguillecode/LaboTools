use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::kittest::Queryable;

use crate::app::Severo;
use crate::inventory::model::Reagent;
use crate::test_window::{H, click, exists, scratch, window};
use crate::ui_state::View;

/// A tall window on the example lab, on `view`.
fn demo(view: View) -> H<'static> {
    let path = scratch(&format!("blots-{:?}", std::thread::current().id()));
    let mut h = window(Severo::for_test(&path, true), vec2(1400.0, 2600.0));
    h.state_mut().state.view = view;
    h.run_steps(4);
    h
}

fn type_in(h: &mut H<'_>, label: &str, text: &str) {
    let input = h.get_by_role_and_label(Role::TextInput, label);
    input.focus();
    input.type_text(text);
    h.run_steps(3);
}

fn choose(h: &mut H<'_>, combo: &str, option: &str) {
    h.get_by_role_and_label(Role::ComboBox, combo).click();
    h.run_steps(3);
    click(h, option, 0);
}

#[test]
fn a_new_blot_gets_lanes_antibodies_and_volumes() {
    let mut h = demo(View::Blots);
    h.state_mut().session.lab.blots.clear();
    h.run_steps(3);
    click(&mut h, "New blot", 0);
    // The title has no label of its own; it is the first multiline field.
    let title = h.get_all_by_role(Role::MultilineTextInput).next().unwrap();
    title.focus();
    title.type_text("p53 test");
    h.run_steps(3);
    click(&mut h, "Add lane", 0);
    click(&mut h, "Add probe", 0);
    type_in(&mut h, "Probe 1 target", "c-Myc");
    choose(&mut h, "Primary antibody", "Anti-c-Myc · c-Myc");
    choose(&mut h, "Secondary antibody", "Anti-rabbit IgG HRP · Rabbit");

    // 20 µg at 2 µg/µL in a 20 µL well with 4x buffer; 10 mL at 1:1000 and 1:3000.
    assert!(exists(
        &h,
        "Lane 1: sample 10.0 µL, buffer 5.0 µL, water 5.0 µL"
    ));
    assert!(exists(&h, "Anti-c-Myc: 10.0 µL in 10 mL"));
    assert!(exists(&h, "Anti-rabbit IgG HRP: 3.3 µL in 10 mL"));
    let blot = &h.state().session.lab.blots[0];
    assert_eq!(blot.name, "p53 test");
    assert_eq!(blot.probes[0].primary_dilution, 1000.0);

    h.state_mut().session.lab.blots[0].lanes[0].ug_per_ul = 0.5;
    h.run_steps(3);
    assert!(exists(
        &h,
        "Lane 1: Does not fit: at most 7.5 ug can be loaded in this lane"
    ));
}

#[test]
fn removing_a_lane_or_probe_keeps_the_other_signals() {
    let mut h = demo(View::Blots);
    assert!(exists(&h, "Open entry"));
    let before = h.state().session.lab.blots[0].clone();

    click(&mut h, "Remove lane", 0);
    assert_eq!(h.state().session.lab.blots[0].lanes, before.lanes[1..]);

    click(&mut h, "Remove probe", 0);
    // The dialog's button comes after the two cards'.
    click(&mut h, "Remove probe", 2);
    let blot = &h.state().session.lab.blots[0];
    assert_eq!(blot.probes, before.probes[1..]);
    let kept = before.probes[1].id;
    for (lane, old) in blot.lanes.iter().zip(&before.lanes[1..]) {
        assert_eq!(lane.signals.len(), 1);
        assert_eq!(lane.signals[&kept], old.signals[&kept]);
    }
}

#[test]
fn a_deleted_antibody_is_unlinked() {
    let mut h = demo(View::Blots);
    let id = h.state().session.lab.blots[0].probes[0].primary.unwrap();
    h.state_mut().session.lab.delete_reagent(id);
    h.run_steps(3);
    assert_eq!(h.state().session.lab.blots[0].probes[0].primary, None);
    assert!(!exists(&h, "Anti-c-Myc: 10.0 µL in 10 mL"));
}

#[test]
fn inventory_filters_antibodies() {
    let mut h = demo(View::Inventory);
    h.state_mut().session.lab.reagents.push(Reagent {
        id: 9999,
        name: "Plain buffer".to_owned(),
        ..Reagent::default()
    });
    h.run_steps(3);
    assert!(exists(&h, "Plain buffer"));
    click(&mut h, "Antibodies", 0);
    assert!(!exists(&h, "Plain buffer"));
    assert!(exists(&h, "Anti-GAPDH"));
}
