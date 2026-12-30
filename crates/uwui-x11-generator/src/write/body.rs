//! The code that holds, reads and writes the members of a message.

use std::fmt::Write as _;

use super::put;
use super::slots::{Count, Optional, Scale, Slot, borrow, number_name};
use crate::library::Plain;

/// The lifetime of what is written, where nothing names it.
pub(super) fn unnamed(life: &str) -> &'static str {
    if life.is_empty() { "" } else { "<'_>" }
}

/// The type that holds the members.
pub(super) fn structure(code: &mut String, rust: &str, slots: &[Slot]) {
    let copy = if slots.iter().all(Slot::copies) {
        "Copy, "
    } else {
        ""
    };
    put!(code, "#[derive(Clone, {copy}Debug, PartialEq, Eq)]");
    let members: Vec<_> = slots.iter().filter_map(Slot::member).collect();
    if members.is_empty() {
        put!(code, "pub struct {rust};");
        return;
    }
    put!(code, "pub struct {rust}{} {{", borrow(slots));
    for (name, of) in members {
        put!(code, "pub {name}: {of},");
    }
    put!(code, "}}");
}

/// The type of the values that are there or not.
pub(super) fn optional(code: &mut String, rust: &str, each: &[Optional]) {
    put!(
        code,
        "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]"
    );
    put!(code, "pub struct {rust} {{");
    let named = || each.iter().filter_map(|it| Some((it, it.slot.member()?)));
    for (_, (name, of)) in named() {
        put!(code, "pub {name}: Option<{of}>,");
    }
    put!(code, "}}\nimpl {rust} {{");
    put!(code, "/// The bits of those that are there.");
    put!(code, "fn mask(&self) -> u32 {{");
    let bits: Vec<_> = named()
        .map(|(it, (name, _))| {
            let there = format!("u32::from(self.{name}.is_some())");
            match it.bit {
                0 => there,
                bit => format!("({there} << {bit})"),
            }
        })
        .collect();
    put!(code, "{}\n}}", bits.join(" | "));
    put!(
        code,
        "fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {{"
    );
    for (it, (name, _)) in named() {
        put!(code, "if let Some({name}) = self.{name} {{");
        write_value(code, &it.slot, name);
        put!(code, "}}");
    }
    put!(code, "Ok(())\n}}\n}}");
}

/// Keeps where what is written or read starts, if a padding counts from there.
pub(super) fn put_start(code: &mut String, slots: &[Slot], start: &str) {
    if slots.iter().any(|slot| matches!(slot, Slot::Align(_))) {
        put!(code, "let start = {start};");
    }
}

pub(super) fn read_header(code: &mut String, rust: &str, slots: &[Slot]) {
    let (life, own) = match borrow(slots) {
        "" => ("", "'_"),
        life => (life, "'b"),
    };
    put!(code, "impl{life} wire::Read<{own}> for {rust}{life} {{");
    put!(
        code,
        "fn read(reader: &mut wire::Reader<{own}>) -> Result<Self, wire::Malformed> {{"
    );
    put_start(code, slots, "reader.place()");
}

/// What lies in a message, in order.
#[derive(Clone, Copy)]
pub(super) enum Piece<'s> {
    /// So many bytes that a type does not hold.
    Skip(u32),
    Member(&'s Slot),
}

/// What lies in a structure.
pub(super) fn all(slots: &[Slot]) -> Vec<Piece<'_>> {
    together(slots.iter().map(Piece::Member))
}

/// What lies in a message after its number: the first member, of one byte, or an empty one; `header` bytes that
/// every message of its kind has; the other members.
pub(super) fn around(header: u32, slots: &[Slot]) -> Result<Vec<Piece<'_>>, String> {
    let (first, rest) = match slots.split_first() {
        None => (Piece::Skip(1), slots),
        Some((first, rest)) if first.is_fixed() && first.least() == 1 => {
            (Piece::Member(first), rest)
        }
        Some(_) => return Err("the first member is not of one byte".to_owned()),
    };
    let rest = rest.iter().map(Piece::Member);
    Ok(together(
        [first, Piece::Skip(header)].into_iter().chain(rest),
    ))
}

/// `pieces`, after so many bytes.
pub(super) fn after(skipped: u32, pieces: Vec<Piece<'_>>) -> Vec<Piece<'_>> {
    together([Piece::Skip(skipped)].into_iter().chain(pieces))
}

/// The same pieces, the skipped bytes that follow one another put together.
fn together<'s>(pieces: impl Iterator<Item = Piece<'s>>) -> Vec<Piece<'s>> {
    let mut together: Vec<Piece<'s>> = Vec::new();
    for piece in pieces {
        let piece = match piece {
            Piece::Member(Slot::Skip(size)) => Piece::Skip(*size),
            piece => piece,
        };
        if let (Some(Piece::Skip(before)), Piece::Skip(size)) = (together.last_mut(), piece)
            && let Some(both) = before.checked_add(size)
        {
            *before = both;
        } else {
            together.push(piece);
        }
    }
    together
}

/// Reads `pieces`, then gives the type that holds all of `slots`, and ends its `impl`.
pub(super) fn read(code: &mut String, slots: &[Slot], pieces: &[Piece]) {
    for piece in pieces {
        match piece {
            Piece::Skip(size) => put!(code, "reader.take({size})?;"),
            Piece::Member(slot) => read_slot(code, slot),
        }
    }
    let names: Vec<_> = slots
        .iter()
        .filter_map(Slot::member)
        .map(|(name, _)| name)
        .collect();
    if names.is_empty() {
        put!(code, "Ok(Self)\n}}\n}}");
    } else {
        put!(code, "Ok(Self {{ {} }})\n}}\n}}", names.join(", "));
    }
}

/// Writes `pieces`.
pub(super) fn write(code: &mut String, pieces: &[Piece]) {
    for piece in pieces {
        match piece {
            Piece::Skip(size) => put!(code, "to.extend_from_slice(&[0; {size}]);"),
            Piece::Member(slot) => write_slot(code, slot),
        }
    }
}

fn read_slot(code: &mut String, slot: &Slot) {
    match slot {
        Slot::Align(size) => put!(code, "reader.align(start, {size});"),
        Slot::Value { name, shape } if shape.is_wide_truth() => {
            put!(
                code,
                "let {name} = <u32 as wire::Read>::read(reader)? != 0;"
            );
        }
        Slot::Value { name, shape } => {
            put!(
                code,
                "let {name}: {} = wire::Read::read(reader)?;",
                shape.rust
            );
        }
        Slot::Meant {
            name,
            enumeration,
            plain,
        } => {
            let number = format!("<{} as wire::Read>::read(reader)?", number_name(*plain));
            let wide = if *plain == Plain::U32 { "" } else { ".into()" };
            put!(code, "let {name} = {enumeration}({number}{wide});");
        }
        Slot::Count { name, plain, .. } => {
            put!(
                code,
                "let {name}: {} = wire::Read::read(reader)?;",
                number_name(*plain)
            );
        }
        Slot::Array { name, shape, count } => {
            put!(
                code,
                "let {name}: [{}; {count}] = wire::Read::read(reader)?;",
                shape.rust
            );
        }
        Slot::List { name, shape, count } => {
            let count = match count {
                Count::Of(count, Scale::One) => format!("{count}.into()"),
                // What is over whole values is left out, as the description's division has it.
                Count::Of(count, Scale::Finer(by)) => format!("u64::from({count}) / {by}"),
                Count::Of(count, Scale::Coarser(by)) => {
                    format!("u64::from({count}).saturating_mul({by})")
                }
                Count::Worked(worked) => format!("{worked}.ok_or(wire::Malformed)?"),
            };
            let does = if shape.is_byte() { "take" } else { "list" };
            put!(code, "let {name} = reader.{does}({count})?;");
        }
        // Pieces of their own; and what a server or another client sends has no switch: `slot` refuses it there.
        Slot::Skip(_) | Slot::Mask { .. } | Slot::Values { .. } => {}
    }
}

fn write_slot(code: &mut String, slot: &Slot) {
    match slot {
        Slot::Align(size) => put!(code, "wire::pad(to, start, {size});"),
        Slot::Value { name, .. } | Slot::Meant { name, .. } => {
            write_value(code, slot, &format!("self.{name}"));
        }
        Slot::Count {
            plain, list, scale, ..
        } => {
            let of = number_name(*plain);
            let said = match scale {
                Scale::One => format!("self.{list}.len()"),
                // Past the largest number, it does not fit either.
                Scale::Finer(by) => format!("self.{list}.len().saturating_mul({by})"),
                Scale::Coarser(by) => format!("wire::whole(self.{list}.len(), {by}, \"{list}\")?"),
            };
            put!(
                code,
                "wire::Write::write(&wire::fit::<_, {of}>({said}, \"{list}\")?, to)?;"
            );
        }
        Slot::Mask {
            name,
            plain,
            values,
        } => {
            let of = number_name(*plain);
            put!(
                code,
                "wire::Write::write(&wire::fit::<_, {of}>(self.{values}.mask(), \"{name}\")?, to)?;"
            );
        }
        Slot::Array { name, .. } => put!(code, "wire::Write::write(&self.{name}[..], to)?;"),
        Slot::List { name, shape, count } => {
            if let Count::Worked(worked) = count {
                put!(
                    code,
                    "if {} != Some(self.{name}.len() as u64) {{",
                    of_self(worked)
                );
                put!(code, "return Err(wire::Unwritable::Unfit(\"{name}\"));\n}}");
            }
            if shape.is_byte() {
                put!(code, "to.extend_from_slice(self.{name});");
            } else {
                put!(code, "wire::Write::write(&self.{name}[..], to)?;");
            }
        }
        Slot::Values { name, .. } => put!(code, "self.{name}.write(to)?;"),
        // A piece of its own.
        Slot::Skip(_) => {}
    }
}

/// Writes the value that `at` names.
fn write_value(code: &mut String, slot: &Slot, at: &str) {
    match slot {
        Slot::Value { shape, .. } if shape.is_wide_truth() => {
            put!(code, "wire::Write::write(&u32::from({at}), to)?;");
        }
        Slot::Meant { plain, .. } if *plain == Plain::U32 => {
            put!(code, "wire::Write::write(&{at}.0, to)?;");
        }
        Slot::Meant { name, plain, .. } => {
            let of = number_name(*plain);
            put!(
                code,
                "wire::Write::write(&wire::fit::<_, {of}>({at}.0, \"{name}\")?, to)?;"
            );
        }
        _ => put!(code, "wire::Write::write(&{at}, to)?;"),
    }
}

/// What [`worked`] gives, on the members of `self`.
fn of_self(worked: &str) -> String {
    worked.replace("u64::from(", "u64::from(self.")
}
