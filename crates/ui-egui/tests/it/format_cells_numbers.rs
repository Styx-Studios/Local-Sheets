//! Format Cells stores only the numbers the person changed: a size, an indent or an angle that the sliders do not
//! reach, as a file can have, is kept by OK.

use egui::accesskit::{Action, ActionRequest, Role, Toggled};
use egui::{Event, Key, Modifiers, PointerButton};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use localsheets_engine::core::CellRef;
use localsheets_engine::model::Style;
use serde_json::{Value as Json, json};

use crate::common::Harness;

fn style(h: &Harness) -> Style {
    let d = h.state().session.active().unwrap();
    d.wb.styles.get(d.wb.active().unwrap().style_id(CellRef::new(0, 0))).clone()
}

/// A1 with `style`, and Format Cells open on `tab`.
fn open(tab: &str, style: &Json) -> Harness {
    let mut h = crate::support::blank_harness(4);
    h.state_mut().run("home.formatCells", json!({"range": "A1", "style": style})).unwrap();
    h.state_mut().open_dialog("formatCells", json!({"tab": tab}));
    h.run_steps(6);
    h
}

/// Clicks the number beside the slider `at` of the tab, which gives it the keyboard.
fn click_number(h: &mut Harness, at: usize) {
    let pos = h.get_all_by_role(Role::SpinButton).nth(at).unwrap().rect().center();
    h.input_mut().events.push(Event::PointerMoved(pos));
    h.run_steps(2);
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    assert!(h.ctx.text_edit_focused(), "number {at} has the keyboard");
}

fn ok(h: &mut Harness) {
    h.get_by_label("   OK   ").click();
    h.run_steps(6);
    assert!(h.state().dialog.is_none());
}

#[test]
fn ok_keeps_the_numbers_nobody_changed() {
    for (tab, numbers, style_json) in [
        ("Font", 1, json!({"font": {"size": 10.5}})),
        ("Font", 1, json!({"font": {"size": 11.25}})),
        ("Font", 1, json!({"font": {"size": 5.0}})),
        ("Font", 1, json!({"font": {"size": 96.0}})),
        // Past what the field takes when typed.
        ("Font", 1, json!({"font": {"size": 500.0}})),
        ("Alignment", 2, json!({"align": {"h": "Left", "indent": 40}})),
        ("Alignment", 2, json!({"align": {"rotation": -37}})),
        // Text stacked from top to bottom.
        ("Alignment", 2, json!({"align": {"rotation": 255}})),
    ] {
        for through_the_fields in [false, true] {
            let mut h = open(tab, &style_json);
            let before = style(&h);
            if through_the_fields {
                for at in 0..numbers {
                    click_number(&mut h, at);
                    h.key_press(Key::Tab);
                    h.run_steps(3);
                }
            }
            ok(&mut h);
            assert_eq!(style(&h), before, "{style_json}, through the fields: {through_the_fields}");
        }
    }
}

#[test]
fn a_typed_angle_is_stored_and_the_indent_stays() {
    let mut h = open("Alignment", &json!({"align": {"h": "Left", "indent": 40, "rotation": 255}}));
    let before = style(&h);
    click_number(&mut h, 1);
    for digit in ["4", "5"] {
        h.input_mut().events.push(Event::Text(digit.into()));
        h.run_steps(2);
    }
    ok(&mut h);
    let after = style(&h);
    assert_eq!((after.align.rotation, after.align.indent), (45, 40));
    h.state_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!(style(&h), before);
}

#[test]
fn the_vertical_text_box_stacks_the_text_and_takes_it_back() {
    for (before, shown, after) in [(255, Toggled::True, 0), (0, Toggled::False, 255), (45, Toggled::False, 255)] {
        let mut h = open("Alignment", &json!({"align": {"rotation": before}}));
        assert_eq!(style(&h).align.rotation, before);
        let stacked = |h: &Harness| h.get_by_role_and_label(Role::CheckBox, "Vertical Text").accesskit_node().toggled();
        assert_eq!(stacked(&h), Some(shown), "{before}");
        h.get_by_role_and_label(Role::CheckBox, "Vertical Text").click();
        h.run_steps(3);
        assert_ne!(stacked(&h), Some(shown), "{before}");
        ok(&mut h);
        assert_eq!(style(&h).align.rotation, after, "{before}");
    }
}

/// The indent in the open dialog, which OK stores.
fn indent(h: &Harness) -> u64 {
    h.state().dialog.as_ref().unwrap().values["style"]["align"]["indent"].as_u64().unwrap()
}

#[test]
fn the_indent_goes_up_and_down_by_one() {
    let mut h = open("Alignment", &json!({"align": {"h": "Left", "indent": 3}}));
    // The arrows on the handle.
    h.get_by_role_and_label(Role::Slider, "Indent").focus();
    h.run_steps(3);
    for key in [Key::ArrowRight, Key::ArrowRight, Key::ArrowLeft] {
        h.key_press(key);
        h.run_steps(2);
    }
    assert_eq!(indent(&h), 4);
    // A screen reader, on the handle and on the number beside it.
    for (role, action, after) in [
        (Role::Slider, Action::Increment, 5),
        (Role::Slider, Action::Decrement, 4),
        (Role::SpinButton, Action::Increment, 5),
        (Role::SpinButton, Action::Increment, 6),
        (Role::SpinButton, Action::Decrement, 5),
    ] {
        let (target_node, target_tree) = h.get_by_role_and_label(role, "Indent").accesskit_node().locate();
        let request = ActionRequest { action, target_node, target_tree, data: None };
        h.input_mut().events.push(Event::AccessKitActionRequest(request));
        h.run_steps(2);
        assert_eq!(indent(&h), after, "{role:?}: {action:?}");
    }
    // The arrows in the number beside it.
    click_number(&mut h, 0);
    h.key_press(Key::ArrowUp);
    h.run_steps(2);
    ok(&mut h);
    assert_eq!(style(&h).align.indent, 6);
}

#[test]
fn the_arrows_go_on_from_a_number_above_the_usual_ones() {
    let number = |h: &Harness, field: &str| h.state().dialog.as_ref().unwrap().values["style"].pointer(field).and_then(Json::as_f64).unwrap();
    for (tab, label, field, style) in [
        ("Font", "Size", "/font/size", json!({"font": {"size": 96.0}})),
        ("Alignment", "Indent", "/align/indent", json!({"align": {"h": "Left", "indent": 40}})),
    ] {
        let mut h = open(tab, &style);
        // On the number, and then on the handle.
        click_number(&mut h, 0);
        for (up, down) in [(Key::ArrowUp, Key::ArrowDown), (Key::ArrowRight, Key::ArrowLeft)] {
            let before = number(&h, field);
            h.key_press(up);
            h.run_steps(2);
            let more = number(&h, field);
            assert!(more > before, "{label}: {before} up is {more}");
            h.key_press(down);
            h.run_steps(2);
            let less = number(&h, field);
            assert!(less < more && less > before / 2.0, "{label}: {more} down is {less}");
            h.get_by_role_and_label(Role::Slider, label).focus();
            h.run_steps(3);
        }
    }
}
