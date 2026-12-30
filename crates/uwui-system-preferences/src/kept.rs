//! The last values known, kept in a file from one run to the next, so that a first frame is drawn in them.
//!
//! A line names the format and its version, then each value that the system said has a line of its own. Nothing is lost with
//! the file: the system says it again. So one that is damaged, or of another version, is left out whole and removed.

use std::fs::{self, File};
use std::io::{self, Read as _, Write as _};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use uwui_types::preferences::{ColorScheme, Contrast, TextSize};
use uwui_types::window::{WindowButton, WindowButtons};

use crate::SystemPreferences;

const HEADER: &str = "# system-preferences 1";

/// The longest file read, far above what is written.
const MAX_FILE: u64 = 4096;

/// What `file` keeps; none where it is not there or does not read.
pub(crate) fn read(file: &Path) -> Option<SystemPreferences> {
    let mut bytes = Vec::new();
    let read = fs::metadata(file).and_then(|found| {
        if !found.is_file() {
            // A pipe would hold the start until someone writes in it.
            return Err(io::Error::other("it is no file"));
        }
        File::open(file)?.take(MAX_FILE).read_to_end(&mut bytes)
    });
    match read {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            tracing::warn!(%error, file = %file.display(), "the preferences kept do not read");
            return None;
        }
    }
    let kept = std::str::from_utf8(&bytes).ok().and_then(parse);
    if kept.is_none() {
        tracing::warn!(file = %file.display(), "the preferences kept are not of this version, or damaged: removed");
        let _ = fs::remove_file(file);
    }
    kept
}

/// Keeps `known` in `file`: written beside it, then put in its place, so that another program reads the old one or the new.
pub(crate) fn write(file: &Path, known: &SystemPreferences) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut beside = file.as_os_str().to_owned();
    // The time too: two programs, each in a sandbox of its own, may have the same number.
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let nanos = now.map_or(0, |since| since.as_nanos());
    beside.push(format!(".{}.{nanos}", std::process::id()));
    let written = File::create(&beside)
        .and_then(|mut new| new.write_all(text(known).as_bytes()))
        .and_then(|()| fs::rename(&beside, file));
    if written.is_err() {
        let _ = fs::remove_file(&beside);
    }
    written
}

fn text(known: &SystemPreferences) -> String {
    let mut lines = vec![HEADER.to_owned()];
    let mut line = |name: &str, value: Option<String>| {
        lines.extend(value.map(|value| format!("{name} {value}")));
    };
    let preferences = &known.preferences;
    let scheme = preferences.color_scheme.map(|scheme| match scheme {
        ColorScheme::Light => "light".to_owned(),
        ColorScheme::Dark => "dark".to_owned(),
    });
    line("color-scheme", scheme);
    line(
        "more-contrast",
        preferences
            .contrast
            .map(|contrast| (contrast == Contrast::More).to_string()),
    );
    // The systems read give one factor for every size.
    line(
        "text-size",
        preferences
            .text_size
            .as_ref()
            .map(|size| size.ratio(1.0).to_string()),
    );
    line(
        "reduced-motion",
        preferences.reduced_motion.map(|asked| asked.to_string()),
    );
    line(
        "reduced-transparency",
        preferences
            .reduced_transparency
            .map(|asked| asked.to_string()),
    );
    line("window-buttons", known.window_buttons.as_ref().map(layout));
    lines.push(String::new());
    lines.join("\n")
}

fn parse(text: &str) -> Option<SystemPreferences> {
    // A line cut short may still read, as a bar without its buttons.
    let mut lines = text.strip_suffix('\n')?.split('\n');
    if lines.next() != Some(HEADER) {
        return None;
    }
    let mut known = SystemPreferences::default();
    let preferences = &mut known.preferences;
    for line in lines {
        let (name, value) = line.split_once(' ')?;
        match name {
            "color-scheme" => {
                preferences.color_scheme = Some(match value {
                    "light" => ColorScheme::Light,
                    "dark" => ColorScheme::Dark,
                    _ => return None,
                });
            }
            "more-contrast" => {
                preferences.contrast = Some(if value.parse().ok()? {
                    Contrast::More
                } else {
                    Contrast::Normal
                });
            }
            "text-size" => {
                preferences.text_size = Some(TextSize::factor(value.parse().ok()?).ok()?);
            }
            "reduced-motion" => preferences.reduced_motion = Some(value.parse().ok()?),
            "reduced-transparency" => preferences.reduced_transparency = Some(value.parse().ok()?),
            "window-buttons" => {
                // `buttons` passes over the names that a desktop has and uwui not: here, they are damage.
                let read = buttons(value).filter(|read| layout(read) == value)?;
                known.window_buttons = Some(read);
            }
            _ => return None,
        }
    }
    Some(known)
}

fn layout(buttons: &WindowButtons) -> String {
    format!("{}:{}", names(buttons.start()), names(buttons.end()))
}

fn names(buttons: &[WindowButton]) -> String {
    let names: Vec<_> = buttons.iter().filter_map(|&button| name(button)).collect();
    names.join(",")
}

fn name(button: WindowButton) -> Option<&'static str> {
    match button {
        WindowButton::Minimize => Some("minimize"),
        WindowButton::Maximize => Some("maximize"),
        WindowButton::Close => Some("close"),
        _ => None,
    }
}

/// The button that desktops, and the file, name `name`.
pub(crate) fn button(name: &str) -> Option<WindowButton> {
    match name.trim() {
        "minimize" => Some(WindowButton::Minimize),
        "maximize" => Some(WindowButton::Maximize),
        "close" => Some(WindowButton::Close),
        _ => None,
    }
}

/// The buttons that `layout` writes, `close:minimize,maximize`: those of the start, then those of the end.
pub(crate) fn buttons(layout: &str) -> Option<WindowButtons> {
    let (start, end) = layout.split_once(':')?;
    Some(WindowButtons::new(
        start.split(',').filter_map(button),
        end.split(',').filter_map(button),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole() -> SystemPreferences {
        let mut known = SystemPreferences::default();
        known.preferences.color_scheme = Some(ColorScheme::Dark);
        known.preferences.contrast = Some(Contrast::More);
        known.preferences.text_size = Some(TextSize::factor(1.35).expect("within its range"));
        known.preferences.reduced_motion = Some(true);
        known.preferences.reduced_transparency = Some(false);
        known.window_buttons = Some(WindowButtons::new([WindowButton::Close], []));
        known
    }

    #[test]
    fn what_is_written_reads_back() {
        for known in [SystemPreferences::default(), whole()] {
            assert_eq!(parse(&text(&known)), Some(known));
        }
    }

    #[test]
    fn a_file_damaged_or_of_another_version_says_nothing() {
        let good = text(&whole());
        assert_eq!(parse(""), None);
        assert_eq!(parse(&good.replace("preferences 1", "preferences 2")), None);
        for (from, to) in [
            ("dark", "darker"),
            ("1.35", "NaN"),
            ("1.35", "400"),
            ("reduced-motion true", "reduced-motion"),
            ("reduced-motion true", "reduced-motion perhaps"),
            ("close:", "close"),
            ("close:", "clothes:"),
            ("close:", "close:maximise"),
            ("color-scheme", "colour"),
        ] {
            let bad = good.replace(from, to);
            assert_ne!(bad, good);
            assert_eq!(parse(&bad), None, "{bad}");
        }
        for cut in 0..good.len() {
            // Between two lines, what is left is good, and the rest unsaid.
            if !good[..cut].ends_with('\n') {
                assert_eq!(parse(&good[..cut]), None, "cut at {cut}");
            }
        }
    }

    #[test]
    fn a_file_is_replaced_whole_in_a_folder_made_for_it() {
        let folder = std::env::temp_dir().join(format!("uwui-kept-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let file = folder.join("application/system-preferences");
        assert_eq!(read(&file), None);
        for known in [whole(), SystemPreferences::default()] {
            write(&file, &known).expect("written");
            assert_eq!(read(&file), Some(known));
        }
        let left = fs::read_dir(folder.join("application")).expect("the folder");
        assert_eq!(left.count(), 1, "nothing is left beside it");
        fs::write(&file, vec![b'#'; 1 << 20]).expect("written");
        assert_eq!(read(&file), None, "a long file is not read whole");
        assert!(!file.exists(), "a damaged file is not met again");
        fs::write(&file, b"# system-preferences 1\n\xff").expect("written");
        assert_eq!(read(&file), None, "it is no text");
        assert!(!file.exists());
        fs::remove_dir_all(&folder).expect("removed");
    }

    /// A pipe in the file's place would hold the start for ever.
    #[cfg(unix)]
    #[test]
    fn a_pipe_is_not_waited_for() {
        let folder = std::env::temp_dir().join(format!("uwui-pipe-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir(&folder).expect("a folder");
        let file = folder.join("system-preferences");
        let made = std::process::Command::new("mkfifo").arg(&file).status();
        assert!(made.expect("mkfifo runs").success());
        assert_eq!(read(&file), None);
        write(&file, &whole()).expect("written in its place");
        assert_eq!(read(&file), Some(whole()));
        fs::remove_dir_all(&folder).expect("removed");
    }
}
