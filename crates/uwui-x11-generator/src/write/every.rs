use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::put;

/// The paths of what the tests go through whole, so that nothing is left out of them.
#[derive(Default)]
pub(super) struct Every {
    /// The types that are read from bytes.
    pub(super) read: BTreeSet<String>,
    /// Those among them that are written too.
    pub(super) written: BTreeSet<String>,
    pub(super) requests: BTreeSet<String>,
    /// The requests that have an answer, then those that have none.
    pub(super) questions: BTreeSet<String>,
    pub(super) orders: BTreeSet<String>,
    /// The modules of the extensions.
    pub(super) extensions: BTreeSet<String>,
    /// The names of the errors, by module.
    pub(super) errors: BTreeMap<String, Vec<String>>,
    /// The enumerations that are types, then those that are modules, with the names of their numbers.
    pub(super) types: BTreeMap<String, Vec<String>>,
    pub(super) modules: BTreeMap<String, Vec<String>>,
}

impl Every {
    /// The file of the tests, whose macros name them.
    pub(super) fn code(&self) -> String {
        let mut code = String::new();
        put!(
            code,
            "//! Everything in uwui-x11's messages, for the tests that leave nothing out."
        );
        put!(code, "//!");
        put!(
            code,
            "//! Written by `crates/uwui-x11-generator`: change the generator, never this file."
        );
        put!(
            code,
            "#![allow(unused_macros, reason = \"each test uses those it needs\")]"
        );
        let plain =
            |paths: &BTreeSet<String>| paths.iter().map(|path| format!("{path},\n")).collect();
        let with_names = |paths: &BTreeMap<String, Vec<String>>| {
            let each =
                |(path, names): (&String, &Vec<String>)| format!("{path}: {},\n", names.join(" "));
            paths.iter().map(each).collect()
        };
        for (name, what, paths) in [
            (
                "every_read",
                "type that is read from bytes",
                plain(&self.read),
            ),
            (
                "every_written",
                "type of these that is written too",
                plain(&self.written),
            ),
            ("every_request", "type of a request", plain(&self.requests)),
            (
                "every_question",
                "type of a request that has an answer",
                plain(&self.questions),
            ),
            (
                "every_order",
                "type of a request that has none",
                plain(&self.orders),
            ),
            (
                "every_extension",
                "module of an extension",
                plain(&self.extensions),
            ),
            (
                "every_error",
                "module that has errors, with their names",
                with_names(&self.errors),
            ),
            (
                "every_enumeration",
                "enumeration that is a type, with its values",
                with_names(&self.types),
            ),
            (
                "every_module",
                "enumeration that is a module, with its numbers",
                with_names(&self.modules),
            ),
        ] {
            let paths: String = paths;
            put!(code, "\n/// Gives the macro of this name every {what}.");
            put!(
                code,
                "macro_rules! {name} {{\n($does:ident) => {{\n$does! {{\n{paths}}}\n}};\n}}"
            );
        }
        code
    }
}
