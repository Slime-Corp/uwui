//! The icon's menu, as an object that the bars read and draw themselves (`com.canonical.dbusmenu`, described in
//! [libdbusmenu](https://github.com/AyatanaIndicators/libdbusmenu/blob/main/libdbusmenu-glib/dbus-menu.xml)).

use std::collections::HashMap;

use uwui_dbus::{Body, ConnectionError, Message, Variant};

use super::{Answered, INVALID, UNKNOWN_METHOD};
use crate::Entry;
use crate::shown::{ITSELF, Numbered};

pub(super) const MENU: &str = "com.canonical.dbusmenu";
pub(super) const PATH: &str = "/StatusNotifierItem/Menu";

/// What a line says of itself.
type Properties = HashMap<String, Variant>;

/// A line: its number, what it says, and those under it, each such a line in a variant.
type Line = (i32, Properties, Vec<Variant>);

/// What a bar tells of a line: its number, what happened, with what, and when.
type Event = (i32, String, Variant, u32);

const UNREADABLE: (&str, &str) = (INVALID, "its arguments do not read");
const NO_LINE: (&str, &str) = (INVALID, "the menu has no such line");

pub(super) fn properties() -> HashMap<String, Variant> {
    [
        ("Version", Variant::new(3_u32)),
        ("TextDirection", Variant::new("ltr")),
        ("Status", Variant::new("normal")),
        ("IconThemePath", Variant::new(Vec::<String>::new())),
    ]
    .map(|(name, value)| (name.to_owned(), value))
    .into()
}

/// What `call` to the menu of `icon`, in its state `revision`, is answered; `pressed` is set to the number of a line that the person
/// chose.
pub(super) fn answer(
    call: &Message,
    icon: &Numbered,
    revision: u32,
    pressed: &mut Option<i32>,
) -> Answered {
    let has = |number: i32| number == ITSELF || icon.lines.iter().any(|&(each, _)| each == number);
    match call.member.as_deref().unwrap_or_default() {
        "GetLayout" => {
            let (parent, depth, names) =
                (call.body::<(i32, i32, Vec<String>)>()).map_err(|_| UNREADABLE)?;
            let line = if parent == ITSELF {
                let under = if depth == 0 { &[][..] } else { &icon.lines };
                let under = under
                    .iter()
                    .map(|(number, line)| Variant::new(leaf(*number, line.as_ref(), &names)));
                (ITSELF, root(&names), under.collect())
            } else {
                let line = icon.lines.iter().find(|(each, _)| *each == parent);
                let (number, line) = line.ok_or(NO_LINE)?;
                leaf(*number, line.as_ref(), &names)
            };
            super::answer((revision, line))
        }
        "GetGroupProperties" => {
            let (numbers, names) =
                (call.body::<(Vec<i32>, Vec<String>)>()).map_err(|_| UNREADABLE)?;
            // None asked for is all of them.
            let asked = |number: i32| numbers.is_empty() || numbers.contains(&number);
            let root = asked(ITSELF).then(|| (ITSELF, root(&names)));
            let lines = (icon.lines.iter())
                .filter(|(number, _)| asked(*number))
                .map(|(number, line)| (*number, said(line.as_ref(), &names)));
            let all: Vec<(i32, Properties)> = root.into_iter().chain(lines).collect();
            super::answer((all,))
        }
        "GetProperty" => {
            let (number, name) = call.body::<(i32, String)>().map_err(|_| UNREADABLE)?;
            let mut said = if number == ITSELF {
                root(&[])
            } else {
                let line = icon.lines.iter().find(|(each, _)| *each == number);
                said(line.ok_or(NO_LINE)?.1.as_ref(), &[])
            };
            let value = (said.remove(&name)).ok_or((INVALID, "the line says no such thing"))?;
            super::answer((value,))
        }
        "Event" => {
            let event = call.body::<Event>().map_err(|_| UNREADABLE)?;
            if !has(event.0) {
                return Err(NO_LINE);
            }
            *pressed = chosen(&event);
            Ok(Body::empty())
        }
        "EventGroup" => {
            let (events,) = call.body::<(Vec<Event>,)>().map_err(|_| UNREADABLE)?;
            let unknown = events.iter().map(|event| event.0);
            let unknown: Vec<i32> = unknown.filter(|&number| !has(number)).collect();
            // A person chooses one line of a menu, which closes.
            *pressed = (events.iter().filter_map(chosen)).find(|&number| has(number));
            super::answer((unknown,))
        }
        // What the bars read is always what shows.
        "AboutToShow" => {
            let (number,) = call.body::<(i32,)>().map_err(|_| UNREADABLE)?;
            if !has(number) {
                return Err(NO_LINE);
            }
            super::answer((false,))
        }
        "AboutToShowGroup" => {
            let (numbers,) = call.body::<(Vec<i32>,)>().map_err(|_| UNREADABLE)?;
            let unknown: Vec<i32> = numbers.into_iter().filter(|&each| !has(each)).collect();
            super::answer((Vec::<i32>::new(), unknown))
        }
        _ => Err((UNKNOWN_METHOD, "the menu has no such method")),
    }
}

/// The signal that tells the bars to read the menu again, in its state `revision`.
pub(super) fn changed(revision: u32) -> Result<Message, ConnectionError> {
    let body = Body::new((revision, ITSELF))?;
    Ok(Message::signal(PATH, MENU, "LayoutUpdated", body))
}

/// The number of the line that `event` says chosen.
fn chosen((number, event, _, _): &Event) -> Option<i32> {
    // The menu whole is not the icon.
    (event == "clicked" && *number != ITSELF).then_some(*number)
}

/// What the menu says of itself, of `names` alone where there are any.
fn root(names: &[String]) -> Properties {
    only(
        [("children-display", Variant::new("submenu"))].into(),
        names,
    )
}

fn leaf(number: i32, line: Option<&Entry>, names: &[String]) -> Line {
    (number, said(line, names), Vec::new())
}

/// What `line` says of itself, a separator without one, of `names` alone where there are any.
fn said(line: Option<&Entry>, names: &[String]) -> Properties {
    let Some(entry) = line else {
        return only([("type", Variant::new("separator"))].into(), names);
    };
    // A bar underlines the letter after one of them: two are one that shows.
    let label = entry.label.replace('_', "__");
    // Said though the line is as most are: KDE changes only what it reads again.
    let mut said = vec![
        ("label", Variant::new(label)),
        ("enabled", Variant::new(entry.enabled)),
        ("visible", Variant::new(true)),
    ];
    if let Some(checked) = entry.checked {
        said.push(("toggle-type", Variant::new("checkmark")));
        said.push(("toggle-state", Variant::new(i32::from(checked))));
    }
    only(said, names)
}

fn only(said: Vec<(&str, Variant)>, names: &[String]) -> Properties {
    let asked = |name: &str| names.is_empty() || names.iter().any(|each| each == name);
    said.into_iter()
        .filter(|(name, _)| asked(name))
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
}

/// What the menu answers, for who reads it first.
pub(super) const DESCRIBED: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node>
  <interface name="com.canonical.dbusmenu">
    <property name="Version" type="u" access="read"/>
    <property name="TextDirection" type="s" access="read"/>
    <property name="Status" type="s" access="read"/>
    <property name="IconThemePath" type="as" access="read"/>
    <method name="GetLayout"><arg type="i" name="parentId" direction="in"/><arg type="i" name="recursionDepth" direction="in"/><arg type="as" name="propertyNames" direction="in"/><arg type="u" name="revision" direction="out"/><arg type="(ia{sv}av)" name="layout" direction="out"/></method>
    <method name="GetGroupProperties"><arg type="ai" name="ids" direction="in"/><arg type="as" name="propertyNames" direction="in"/><arg type="a(ia{sv})" name="properties" direction="out"/></method>
    <method name="GetProperty"><arg type="i" name="id" direction="in"/><arg type="s" name="name" direction="in"/><arg type="v" name="value" direction="out"/></method>
    <method name="Event"><arg type="i" name="id" direction="in"/><arg type="s" name="eventId" direction="in"/><arg type="v" name="data" direction="in"/><arg type="u" name="timestamp" direction="in"/></method>
    <method name="EventGroup"><arg type="a(isvu)" name="events" direction="in"/><arg type="ai" name="idErrors" direction="out"/></method>
    <method name="AboutToShow"><arg type="i" name="id" direction="in"/><arg type="b" name="needUpdate" direction="out"/></method>
    <method name="AboutToShowGroup"><arg type="ai" name="ids" direction="in"/><arg type="ai" name="updatesNeeded" direction="out"/><arg type="ai" name="idErrors" direction="out"/></method>
    <signal name="LayoutUpdated"><arg type="u" name="revision"/><arg type="i" name="parent"/></signal>
  </interface>
</node>
"#;
