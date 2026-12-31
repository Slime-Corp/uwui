//! The rules found by what they select, against each one tried on each element.

use crate::host::TargetId;
use crate::text::Fonts;
use crate::theme::StyleSheet;
use crate::tree::{Children, Element, ElementId, Key, RootSettings, Ui};

/// A generator of numbers that repeats from its seed: xorshift.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound as u64) as usize
    }

    fn chance(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }

    fn one<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.below(of.len())]
    }
}

const CLASSES: [&str; 3] = ["a", "b", "c"];

/// A sheet of `count` rules, each asking for some of all that a rule may ask.
fn sheet(numbers: &mut Numbers, count: usize) -> StyleSheet {
    let mut text = String::new();
    for rule in 0..count {
        let mut select = String::from("select");
        if numbers.chance(2) {
            select += &format!(
                " kind={}",
                numbers.one(&["Container", "Label", "Button", "Scroll"])
            );
        }
        if numbers.chance(4) {
            select += &format!(
                " key=\"{}\"",
                numbers.one(&["one", "two", "#0", "#1", "#2"])
            );
        }
        select += " {\n";
        if numbers.chance(3) {
            select += &format!(
                "        classes {} {}\n",
                numbers.one(&CLASSES),
                numbers.one(&CLASSES)
            );
        }
        if numbers.chance(4) {
            select += "        states Checked\n";
        }
        if numbers.chance(4) {
            select += &format!("        inside class={}\n", numbers.one(&CLASSES));
        }
        text += &format!("r{rule} {{\n    {select}    }}\n    paint opacity=0.5\n}}\n");
    }
    StyleSheet::from_text("random.style.kdl", text)
}

fn grow(children: &mut Children<'_>, numbers: &mut Numbers, depth: usize) {
    for place in 0..numbers.below(4) {
        let key = match numbers.below(5) {
            0 => Key::from("one"),
            1 => Key::from("two"),
            // A name written as a rule writes a number.
            2 => Key::from("#1"),
            _ => Key::from(place),
        };
        let mut element = match numbers.below(4) {
            0 => Element::label("text"),
            1 => Element::button("text"),
            2 => Element::scroll(),
            _ => Element::container(),
        };
        for _ in 0..numbers.below(3) {
            element = element.class(numbers.one(&CLASSES));
        }
        children.add(key, element, |children| {
            if depth > 0 {
                grow(children, numbers, depth - 1);
            }
        });
    }
}

#[test]
fn the_rules_found_for_an_element_are_those_that_select_it_in_their_order() {
    let mut numbers = Numbers(0x9e37_79b9_7f4a_7c15);
    let mut found = 0;
    for case in 0..300 {
        let mut ui = Ui::new(Fonts::new());
        let count = numbers.below(12);
        ui.set_style(&[sheet(&mut numbers, count)], &[])
            .expect("a sheet that reads");
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
        ui.build(root, 0, |children| grow(children, &mut numbers, 3));
        let ids: Vec<ElementId> = ui.nodes().map(|(id, _)| id).collect();
        for &id in &ids {
            if numbers.chance(2) {
                let state = ui.state(id).expect("there").checked(true);
                ui.set_state(id, state);
            }
        }
        for id in ids {
            let each =
                (0..ui.rules.len() as u32).filter(|&at| ui.selects(&ui.rules[at as usize], id));
            let each: Vec<u32> = each.collect();
            let mut selected = vec![7];
            ui.select(id, &mut selected);
            assert_eq!(selected, each, "case {case}, {:?}", ui.path_text(id));
            found += selected.len();
        }
    }
    assert!(found > 1_000, "{found} rules found: the trial says little");
}

#[test]
fn an_element_is_tried_against_no_rule_for_another() {
    let rules: String = (0..500)
        .map(|at| format!("c{at} {{\n    select {{ classes c{at}; }}\n    paint opacity=0.5\n}}\nk{at} {{\n    select kind=Slider {{ states Checked; }}\n    paint opacity=0.5\n}}\n"))
        .collect();
    let mut ui = Ui::new(Fonts::new());
    ui.set_style(&[StyleSheet::from_text("many.style.kdl", rules)], &[])
        .expect("a sheet that reads");
    let element = Element::label("text").class("c7");
    let mut tried = Vec::new();
    let kind = super::kind_name(&element.kind);
    ui.rules
        .that_may_select(kind, &Key::from("one"), &element.classes, &mut tried);
    assert_eq!(tried, [14]);
}
