#![doc = include_str!("../README.md")]
// A public enumeration may gain cases, and a public structure fields, without breaking a program.
#![warn(clippy::exhaustive_enums, clippy::exhaustive_structs)]

mod image;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(not(any(target_os = "linux", windows)))]
mod none;
#[cfg(windows)]
mod windows;

use std::error::Error;
use std::rc::Rc;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(not(any(target_os = "linux", windows)))]
use none as platform;
use uwui_system::{ActivationToken, Answer, System, promise};
#[cfg(windows)]
use windows as platform;

pub use image::{Image, ImageError};

/// The most buttons that every system shows: Windows' own bound.
const BUTTONS: usize = 5;

/// The most characters of a title and of a text: more than any system shows, and few enough for Windows, which refuses a
/// long one whole: the longest that these and the buttons make, all of it escaped, was tried there.
const TITLE: usize = 200;
const TEXT: usize = 1000;

/// How many notifications wait for the person before the oldest is withdrawn: what Windows keeps of a program's.
#[cfg(any(target_os = "linux", windows))]
const MOST: usize = 20;

/// What a notification says and offers.
///
/// ```no_run
/// # async fn tell(system: &uwui_system::System) -> Result<(), uwui_notifications::NotificationError> {
/// use uwui_notifications::{Notification, Notifications};
///
/// let notifications = Notifications::new(system, "Notes");
/// let question = Notification::new("Delete the list?")
///     .text("Groceries, 12 lines")
///     .button("keep", "Keep")
///     .button("delete", "Delete…");
/// notifications.show("groceries", question).await?;
/// let press = notifications.pressed().await;
/// println!("{:?} of {}", press.button(), press.notification());
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notification {
    title: String,
    text: String,
    image: Option<Image>,
    buttons: Vec<Button>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Button {
    name: String,
    label: String,
}

impl Notification {
    /// A notification that says `title`, on one line, of which a system shows the beginning.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// Says `text` under the title: plain, whatever it holds. A system shows the first lines.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    /// Shows `image` beside the text.
    #[must_use]
    pub fn image(mut self, image: Image) -> Self {
        self.image = Some(image);
        self
    }

    /// Adds a button that reads `label`, which [`Press::button`] calls `name`. Five at most. A
    /// few desktops show none, and tell of no press: what a button does is to be reached from a window too.
    ///
    /// Any program of the person's session may press it: what cannot be undone is asked again in a window.
    #[must_use]
    pub fn button(mut self, name: impl Into<String>, label: impl Into<String>) -> Self {
        self.buttons.push(Button {
            name: name.into(),
            label: label.into(),
        });
        self
    }

    /// As every system takes it.
    fn asked(self) -> Result<Asked, NotificationError> {
        if self.buttons.len() > BUTTONS {
            return Err(NotificationError::TooManyButtons);
        }
        let (names, labels) = (self.buttons.into_iter())
            .map(|button| (button.name, line(&button.label)))
            .unzip();
        Ok(Asked {
            title: line(&self.title),
            text: cut(&self.text, TEXT, |each| each == '\n'),
            image: self.image,
            labels,
            names,
        })
    }
}

/// `text` on one line.
fn line(text: &str) -> String {
    cut(text, TITLE, |_| false)
}

/// The first characters of `text`, `most` of them, without those that control a terminal or that no system takes, but where `keeps`
/// says so.
fn cut(text: &str, most: usize, keeps: fn(char) -> bool) -> String {
    let refused = |each: &char| each.is_control() || matches!(each, '\u{fffe}' | '\u{ffff}');
    let text = text.replace("\r\n", "\n");
    // One that parts two words still does.
    let spaced = text.chars().map(|each| {
        if each.is_control() && each.is_whitespace() && !keeps(each) {
            ' '
        } else {
            each
        }
    });
    let mut shown = spaced.filter(|each| keeps(*each) || !refused(each));
    let mut cut: String = shown.by_ref().take(most).collect();
    if shown.next().is_some() {
        cut.pop();
        cut.push('…');
    }
    cut
}

/// `text` as markup that reads as it is.
#[cfg(any(target_os = "linux", windows))]
fn escaped(text: &str) -> String {
    let mut markup = String::with_capacity(text.len());
    for each in text.chars() {
        match each {
            '&' => markup.push_str("&amp;"),
            '<' => markup.push_str("&lt;"),
            '>' => markup.push_str("&gt;"),
            // It would end what Windows reads between two.
            '"' => markup.push_str("&quot;"),
            _ => markup.push(each),
        }
    }
    markup
}

/// A notification, within what every system takes.
#[derive(Clone, Debug)]
#[cfg_attr(
    not(any(target_os = "linux", windows)),
    expect(dead_code, reason = "this crate shows nothing there")
)]
struct Asked {
    title: String,
    text: String,
    image: Option<Image>,
    /// What the buttons read, and what the program calls them.
    labels: Vec<String>,
    names: Vec<String>,
}

/// Whether the system took a notification.
type Shown = Result<(), NotificationError>;

/// Why a notification does not show.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum NotificationError {
    /// The system has no notifications: on Linux, a desktop without a server of them, or without a bus that takes the program;
    /// on Windows, one without its shell or whose service of notifications does not run; and elsewhere, where this crate
    /// shows none yet.
    #[error("the system offers no notifications")]
    Unavailable,
    /// What shows them ended before it said that it had this one.
    #[error("what shows the notifications ended before it answered")]
    Gone,
    /// The answer does not read.
    #[error("what shows the notifications gave an answer that does not read")]
    Unreadable,
    /// It has more than five buttons.
    #[error("a notification has {BUTTONS} buttons at most")]
    TooManyButtons,
    /// The system refused.
    #[error("the system shows no notification")]
    Refused(#[source] Box<dyn Error + Send + Sync>),
}

/// The notifications of a program, each under a name that the program gives it.
///
/// Its clones are the same. Once the last goes, as when the program ends, what still shows is withdrawn: nobody would answer its
/// press. On Linux, the system is told at the next turn of the program's loop, one more of which a program that ends makes, as uwui's
/// host does; on Windows, from that last one's end, which waits for it, a second at most. A program that is killed leaves them on the
/// screen, as one does on Linux that panics or ends before the system said that it has a notification. On Windows, the first
/// notification of its next start takes them back.
#[derive(Clone, Debug)]
pub struct Notifications(Rc<platform::Desk>);

impl Notifications {
    /// The notifications that the program shows through `system`, which bear its name as a person reads it, `program`. Nothing is
    /// asked of the system yet.
    #[must_use]
    pub fn new(system: &System, program: impl Into<String>) -> Self {
        let program = line(&program.into());
        Self(Rc::new(platform::Desk::new(system, program)))
    }

    /// Shows `notification` under `name`, or puts it in the place of the one that shows under that name. It is asked of the system
    /// from this call, whether or not the answer is awaited.
    ///
    /// The answer says that the system has it, or that it gave way before the system was asked, to another of its name or to
    /// [`withdraw`](Notifications::withdraw). It never comes from a system that hangs. A person who wants quiet may see the
    /// notification later, or never.
    ///
    /// Of more than twenty that wait for the person, the oldest is withdrawn, as Windows does, and before the system had it where they
    /// are shown at once. On Linux, while twenty more wait for a system that is late to answer, a new
    /// name is refused.
    pub fn show(&self, name: impl Into<String>, notification: Notification) -> Answer<Shown> {
        let (mut promise, answer) = promise(Err(NotificationError::Unavailable));
        match notification.asked() {
            Ok(asked) => self.0.show(name.into(), asked, promise),
            Err(error) => promise.tell(Err(error)),
        }
        answer
    }

    /// Takes the notification `name` back, as once the person answered elsewhere. Nothing where none shows. A press that the program
    /// did not take yet goes with it.
    pub fn withdraw(&self, name: &str) {
        self.0.withdraw(name);
    }

    /// The next press of the person's, on a notification or on one of its buttons, which ends that notification.
    ///
    /// It waits for as long as the program runs. One task at a time awaits it; of the presses that none takes, the last twenty wait.
    pub async fn pressed(&self) -> Press {
        std::future::poll_fn(|context| self.0.poll_pressed(context)).await
    }
}

/// What a person pressed.
///
/// It is **not proof of the person:** any program of their session may press a notification. One that would approve something opens
/// the question in a window instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Press {
    notification: String,
    button: Option<String>,
    token: ActivationToken,
}

impl Press {
    /// The name under which the program showed the notification.
    #[must_use]
    pub fn notification(&self) -> &str {
        &self.notification
    }

    /// The name of the button; none where the person pressed the notification itself, which most often means to see what it is about.
    #[must_use]
    pub fn button(&self) -> Option<&str> {
        self.button.as_deref()
    }

    /// What lets one of the program's windows come to the front for this press.
    #[must_use]
    pub fn token(&self) -> &ActivationToken {
        &self.token
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_cut_and_bears_nothing_that_a_system_refuses() {
        let asked = Notification::new("A\0 title\non\tone line\u{1b}[31m")
            .text("two\nlines\r\n\u{ffff}<b>&\rand\u{b}more")
            .button("a", "Yes\n")
            .asked()
            .expect("a good one");
        assert_eq!(asked.title, "A title on one line[31m");
        assert_eq!(asked.text, "two\nlines\n<b>& and more");
        assert_eq!((&*asked.labels[0], &*asked.names[0]), ("Yes ", "a"));

        let long = |count| "é".repeat(count);
        let of = |count| Notification::new("").text(long(count)).asked();
        assert_eq!(of(TEXT).expect("a good one").text, long(TEXT));
        let cut = format!("{}…", long(TEXT - 1));
        assert_eq!(of(TEXT + 1).expect("a good one").text, cut);
    }

    #[test]
    fn more_buttons_than_a_system_shows_are_refused() {
        let of = |count| {
            let empty = Notification::new("");
            (0..count)
                .fold(empty, |all, each| all.button(each.to_string(), ""))
                .asked()
        };
        assert!(of(BUTTONS).is_ok());
        assert!(matches!(
            of(BUTTONS + 1),
            Err(NotificationError::TooManyButtons)
        ));
    }
}
