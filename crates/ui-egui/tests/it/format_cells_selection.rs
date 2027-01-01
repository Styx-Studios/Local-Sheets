//! Format Cells shows the active cell, and OK gives the other selected cells only what the person chose.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use localsheets_engine::core::CellRef;
use localsheets_engine::model::{BorderStyle, Borders, Color, Fill, HAlign, NumFmt, PatternType, Style, Underline};
use localsheets_ui_egui::control::{Outcome, handle};
use serde_json::{Value as Json, json};

use crate::common::Harness;

/// A1, the active cell of A1:B1, and B1 with their own styles, and Format Cells open on `tab`.
fn open(tab: &str, a1: &Json, b1: &Json) -> Harness {
    let mut h = crate::support::blank_harness(4);
    for (cell, style) in [("A1", a1), ("B1", b1)] {
        h.state_mut().run("home.formatCells", json!({"range": cell, "style": style})).unwrap();
    }
    h.state_mut().run("selection.set", json!({"range": "A1:B1"})).unwrap();
    h.state_mut().open_dialog("formatCells", json!({"tab": tab}));
    h.run_steps(6);
    h
}

/// The styles of A1 and B1.
fn styles(h: &Harness) -> [Style; 2] {
    let d = h.state().session.active().unwrap();
    [0, 1].map(|col| d.wb.styles.get(d.wb.active().unwrap().style_id(CellRef::new(0, col))).clone())
}

fn undo_steps(h: &Harness) -> usize {
    h.state().session.active().unwrap().undo.len()
}

fn click(h: &mut Harness, role: Role, label: &str) {
    h.get_by_role_and_label(role, label).click();
    h.run_steps(3);
}

fn ok(h: &mut Harness) {
    h.get_by_label("   OK   ").click();
    h.run_steps(6);
    assert!(h.state().dialog.is_none());
    assert!(h.state().message.is_none(), "{:?}", h.state().message);
}

/// Something in every tab.
fn red() -> Json {
    let line = json!({"style": "Thick", "color": {"Rgb": 0x00C8_1E1E}});
    json!({
        "font": {"name": "Arial", "size": 20.0, "bold": true, "underline": "Double", "vert": "Superscript", "color": {"Theme": [5, 400]}},
        "fill": {"pattern": "Gray50", "fg": {"Theme": [4, 0]}, "bg": {"Rgb": 0x00FF_FF00}},
        "borders": {"top": line, "left": line, "diag_up": line},
        "align": {"h": "Right", "v": "Top", "wrap": true, "indent": 3, "rotation": 45},
        "num_fmt": "0.00%",
        "protection": {"locked": false, "hidden": true},
    })
}

#[test]
fn ok_without_a_choice_changes_no_cell() {
    for tab in ["Number", "Alignment", "Font", "Border", "Fill", "Protection"] {
        let mut h = open(tab, &json!({"font": {"size": 10.5}}), &red());
        let (before, undo) = (styles(&h), undo_steps(&h));
        let workbook = h.state().session.active().unwrap().wb.clone();
        // A look at every tab is no choice either.
        for other in ["Number", "Alignment", "Font", "Border", "Fill", "Protection", tab] {
            h.state_mut().dialog.as_mut().unwrap().tab = other.into();
            h.run_steps(2);
        }
        ok(&mut h);
        assert_eq!((styles(&h), undo_steps(&h)), (before, undo), "{tab}");
        assert!(std::sync::Arc::ptr_eq(&workbook, &h.state().session.active().unwrap().wb), "{tab}: nothing to save");
    }
}

#[test]
fn only_the_field_chosen_goes_to_the_other_cells() {
    type Change = fn(&mut Style);
    let cases: [(&str, Role, &str, Change); 8] = [
        ("Font", Role::CheckBox, "Italic", |s| s.font.italic = true),
        ("Font", Role::RadioButton, "Single", |s| s.font.underline = Underline::Single),
        ("Alignment", Role::RadioButton, "Justify", |s| s.align.h = HAlign::Justify),
        ("Alignment", Role::CheckBox, "Shrink to fit", |s| s.align.shrink = true),
        ("Number", Role::Button, "0.00E+00", |s| s.num_fmt = NumFmt::new("0.00E+00")),
        // The line keeps its own colour.
        ("Border", Role::Button, "Top double", |s| s.borders.top.style = BorderStyle::Double),
        ("Fill", Role::Button, "No Color", |s| s.fill = Fill::default()),
        ("Protection", Role::CheckBox, "Hidden", |s| s.protection.hidden = true),
    ];
    for (tab, role, label, change) in cases {
        let mut h = open(tab, &json!({"font": {"size": 10.5}}), &red());
        let (mut expected, undo) = (styles(&h), undo_steps(&h));
        // "Justify" is in both directions: the first is the horizontal one.
        h.get_all_by_role_and_label(role, label).next().unwrap().click();
        h.run_steps(3);
        ok(&mut h);
        expected.iter_mut().for_each(change);
        assert_eq!(styles(&h), expected, "{tab}: {label}");
        assert_eq!(undo_steps(&h), undo + 1, "{tab}: {label}");
        h.state_mut().run("edit.undo", json!({})).unwrap();
        assert_eq!(styles(&h)[1].font.size, 20.0);
    }
}

#[test]
fn choosing_what_the_active_cell_has_already_makes_the_others_alike() {
    // No border, no fill and Left are what A1 shows when the dialog opens.
    let mut h = open("Border", &json!({"align": {"h": "Left"}}), &red());
    click(&mut h, Role::Button, "None");
    h.state_mut().dialog.as_mut().unwrap().tab = "Fill".into();
    h.run_steps(3);
    click(&mut h, Role::Button, "No Color");
    h.state_mut().dialog.as_mut().unwrap().tab = "Alignment".into();
    h.run_steps(3);
    click(&mut h, Role::RadioButton, "Left");
    ok(&mut h);
    let [_, b1] = styles(&h);
    assert_eq!((b1.borders, b1.fill.pattern, b1.align.h), (Borders::default(), PatternType::None, HAlign::Left));
    assert_eq!((b1.font.size, b1.align.rotation), (20.0, 45), "the rest stays");
}

#[test]
fn a_box_ticked_and_cleared_again_is_a_choice() {
    let mut h = open("Font", &json!({"font": {"size": 10.5}}), &red());
    click(&mut h, Role::CheckBox, "Bold");
    click(&mut h, Role::CheckBox, "Bold");
    ok(&mut h);
    let [a1, b1] = styles(&h);
    assert_eq!((a1.font.bold, b1.font.bold), (false, false));
    assert_eq!((a1.font.size, b1.font.size), (10.5, 20.0));
}

#[test]
fn a_style_set_by_a_script_is_stored() {
    let mut h = open("Font", &json!({"font": {"size": 10.5}}), &red());
    let mut style = h.state().dialog.as_ref().unwrap().values["style"].clone();
    style["font"]["color"] = json!({"Rgb": 0x00FF_0000});
    let ctx = h.ctx.clone();
    let Outcome::Done(reply) = handle(h.state_mut(), &ctx, "ui.dialog.set", &json!({"field": "style", "value": style})) else { panic!() };
    assert_eq!(reply["ok"], json!(true));
    h.run_steps(2);
    ok(&mut h);
    let [a1, b1] = styles(&h);
    assert_eq!((a1.font.color, b1.font.color), (Color::Rgb(0x00FF_0000), Color::Rgb(0x00FF_0000)), "over the theme's colour too");
    assert_eq!((a1.font.size, b1.font.size), (10.5, 20.0));
}
