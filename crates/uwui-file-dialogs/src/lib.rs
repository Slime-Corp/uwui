#![doc = include_str!("../README.md")]
// A public enumeration may gain cases, and a public structure fields, without breaking a program.
#![warn(clippy::exhaustive_enums, clippy::exhaustive_structs)]

mod answer;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(not(any(target_os = "linux", windows)))]
mod none;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
use self::windows as platform;
#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(not(any(target_os = "linux", windows)))]
use none as platform;

use std::error::Error;
use std::path::PathBuf;

use uwui_system::{Parent, System, WindowName};

pub use answer::Answer;
use answer::{Promise, promise};

/// A window of the system's that lets a person choose files, a folder, or where to save.
///
/// ```no_run
/// # async fn attach(system: &uwui_system::System) -> Result<(), uwui_file_dialogs::FileDialogError> {
/// use uwui_file_dialogs::FileDialog;
///
/// if let Some(files) = FileDialog::new().title("Attach").open_several(system).await? {
///     println!("{} files", files.len());
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Debug, Default)]
pub struct FileDialog {
    beginning: Beginning,
    parent: Option<Parent>,
}

/// How the window begins.
#[derive(Clone, Debug, Default)]
struct Beginning {
    title: Option<String>,
    folder: Option<PathBuf>,
}

/// The program's window that one of the system's stands on, and its name, where the system gives one.
type Under = Option<(Parent, Option<WindowName>)>;

/// What a window lets a person choose.
#[derive(Clone, Debug, PartialEq)]
enum Asked {
    File,
    Files,
    Folder,
    /// Where to save, under a name to begin with.
    Save(Option<String>),
}

/// Why nothing tells what a person chose.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum FileDialogError {
    /// The system has no such window: on Linux, a desktop without a portal that chooses files, or without a bus that takes the
    /// program; and macOS, Android and the web, on which this crate shows none yet.
    #[error("the system offers no window that chooses files")]
    Unavailable,
    /// What showed the window ended before the person chose.
    #[error("what showed the window that chooses files ended before the answer")]
    Gone,
    /// The answer is not one that names files of this computer.
    #[error("the window that chooses files gave an answer that does not read")]
    Unreadable,
    /// The system refused.
    #[error("the system shows no window that chooses files")]
    Refused(#[source] Box<dyn Error + Send + Sync>),
}

impl FileDialog {
    /// A window with the system's own title, which opens where the system chooses.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Titles the window, for what the program does with the choice.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        // No system takes the character that ends a text.
        self.beginning.title = Some(title.into().replace('\0', ""));
        self
    }

    /// Opens the window in `folder`, an absolute path. The system may choose another, and does where it is not there.
    #[must_use]
    pub fn folder(mut self, folder: impl Into<PathBuf>) -> Self {
        self.beginning.folder = Some(folder.into());
        self
    }

    /// Has the window stand on `parent`, one of the program's: above it, the person answering before they go on there where the
    /// system does so, and closed with it, which gives no file. Without one, the system places it alone.
    #[must_use]
    pub fn over(mut self, parent: &Parent) -> Self {
        self.parent = Some(parent.clone());
        self
    }

    /// Shows it, for the person to choose a file that is there.
    pub fn open(self, system: &System) -> Answer<PathBuf> {
        self.ask(system, Asked::File, only)
    }

    /// Shows it, for the person to choose one or several files that are there.
    pub fn open_several(self, system: &System) -> Answer<Vec<PathBuf>> {
        self.ask(system, Asked::Files, |files| {
            (!files.is_empty()).then_some(files)
        })
    }

    /// Shows it, for the person to choose a folder.
    pub fn open_folder(self, system: &System) -> Answer<PathBuf> {
        self.ask(system, Asked::Folder, only)
    }

    /// Shows it, for the person to choose where to save, under `name` to begin with. Nothing is written: the program does, and
    /// the system asks the person before it gives the name of a file that is there.
    ///
    /// `name` may come from anyone: what stands before its last `/` or `\` is left out, with the characters that show nothing, but for those that
    /// join letters.
    pub fn save(self, system: &System, name: &str) -> Answer<PathBuf> {
        self.ask(system, Asked::Save(file_name(name)), only)
    }

    fn ask<T>(
        self,
        system: &System,
        asked: Asked,
        take: fn(Vec<PathBuf>) -> Option<T>,
    ) -> Answer<T> {
        let (mut promise, answer) = promise(FileDialogError::Unavailable, take);
        if system.is_absent() {
            return answer;
        }
        let system = system.clone();
        let Self { beginning, parent } = self;
        match parent {
            None => platform::show(&system, beginning, asked, None, promise),
            Some(parent) => {
                // What is said if the program's window closes before it has a name.
                promise.tell(Ok(None));
                parent.clone().once_named(move |name| {
                    promise.tell(Err(FileDialogError::Unavailable));
                    platform::show(&system, beginning, asked, Some((parent, name)), promise);
                });
            }
        }
        answer
    }
}

/// The one file of an answer that must have one.
fn only(files: Vec<PathBuf>) -> Option<PathBuf> {
    <[PathBuf; 1]>::try_from(files).ok().map(|[file]| file)
}

/// The name of a file that `name` ends with, for a person to begin with; none where nothing is left.
fn file_name(name: &str) -> Option<String> {
    let last = name.rsplit(['/', '\\']).next()?;
    let shown: String = last.chars().filter(|each| !hidden(*each)).collect();
    let shown = shown.trim();
    // Judged as a person sees it: what is kept to join letters shows nothing alone, nor between spaces.
    let seen: String = shown.chars().filter(|each| !joins(*each)).collect();
    (!matches!(seen.trim(), "" | "." | "..")).then(|| shown.to_owned())
}

/// Whether `character` joins or parts two letters, or chooses the form of the one before it.
fn joins(character: char) -> bool {
    matches!(character, '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}')
}

/// Whether `character` shows nothing, shows as a blank that is no space, or turns the order of those around it:
/// `photo\u{202e}gpj.exe` shows as `photoexe.jpg`.
///
/// These are Unicode's `Default_Ignorable_Code_Point`, its separators of lines and paragraphs, and the signs drawn blank. Kept:
/// what [`joins`], with which Persian words and emoji are written, and which the name of an agent does without (`uwui`'s
/// `agents::consent`, where the full list comes from a library).
fn hidden(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{ad}'
                | '\u{34f}'
                | '\u{61c}'
                | '\u{115f}'..='\u{1160}'
                | '\u{17b4}'..='\u{17b5}'
                | '\u{180b}'..='\u{180f}'
                | '\u{200b}'
                | '\u{200e}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{2800}'
                | '\u{3164}'
                | '\u{feff}'
                | '\u{ffa0}'
                | '\u{fff0}'..='\u{fffb}'
                | '\u{13441}'..='\u{13442}'
                | '\u{1bca0}'..='\u{1bca3}'
                | '\u{1d159}'
                | '\u{1d173}'..='\u{1d17a}'
                | '\u{e0000}'..='\u{e00ff}'
                | '\u{e01f0}'..='\u{e0fff}'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_to_save_under_leads_to_no_other_folder_and_hides_nothing() {
        for (given, shown) in [
            ("report.pdf", Some("report.pdf")),
            ("Ma liste, été.txt", Some("Ma liste, été.txt")),
            ("../../.bashrc", Some(".bashrc")),
            ("C:\\Windows\\system.ini", Some("system.ini")),
            ("photo\u{202e}gpj.exe", Some("photogpj.exe")),
            ("a\0b\n.txt", Some("ab.txt")),
            (
                "a\u{61c}b\u{2028}c\u{3164}d\u{2800}\u{e0041}.txt",
                Some("abcd.txt"),
            ),
            (
                "می\u{200c}خواهم 👩\u{200d}💻.txt",
                Some("می\u{200c}خواهم 👩\u{200d}💻.txt"),
            ),
            ("", None),
            ("folder/", None),
            ("..", None),
            (" . ", None),
            ("\u{200b}", None),
            ("\u{200c}\u{fe0f}", None),
            ("\u{200c} \u{fe0f}", None),
            (".\u{200d}", None),
            ("\u{fe0f}. \u{200c}.", Some("\u{fe0f}. \u{200c}.")),
            (".\u{200d}.", None),
            ("\u{200c} ..", None),
            ("\u{13441}\u{13442}", None),
            ("a\u{13441}.txt", Some("a.txt")),
        ] {
            assert_eq!(file_name(given).as_deref(), shown, "{given:?}");
        }
    }
}
