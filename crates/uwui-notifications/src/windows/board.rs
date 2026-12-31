//! What Windows holds of a program's: its name in the registry, its toasts, and the files of their images.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use uwui_system::Identity;
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{
    ToastActivatedEventArgs, ToastDismissalReason, ToastDismissedEventArgs, ToastFailedEventArgs,
    ToastNotification, ToastNotificationHistory, ToastNotificationManager, ToastNotifier,
};
use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, REGDB_E_CLASSNOTREG, WIN32_ERROR, WPN_E_PLATFORM_UNAVAILABLE,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPEN_CREATE_OPTIONS, REG_OPTION_NON_VOLATILE,
    REG_OPTION_VOLATILE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegGetValueW,
    RegSetKeyValueW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
};
use windows::core::{HSTRING, IInspectable, Interface, PCWSTR, Ref, Result, w};

use super::Shared;
use crate::{Asked, Image, NotificationError, escaped};

/// Where Windows reads by which name a person knows a program that nothing installed.
const PROGRAMS: &str = r"Software\Classes\AppUserModelId";

/// What the program shows through Windows, from the thread that made it.
pub(super) struct Board {
    /// The program's name for Windows, its AppUserModelID.
    name: HSTRING,
    /// What parts these notifications from those of another start of the program, whose places have the same numbers.
    group: HSTRING,
    notifier: ToastNotifier,
    history: ToastNotificationHistory,
    images: Option<Images>,
    /// Those that Windows was given, by their places. It tells of their presses for as long as they are held.
    toasts: HashMap<u32, Toast>,
}

struct Toast {
    _held: ToastNotification,
    image: Option<PathBuf>,
}

impl Board {
    pub(super) fn open(identity: &Identity, program: &str) -> Result<Self> {
        /// Apart in each: a program may make several.
        static BOARDS: AtomicU32 = AtomicU32::new(0);

        // Without it, Windows takes each toast and shows none, without a word.
        introduce(identity, program)?;
        let name = HSTRING::from(identity.as_str());
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&name)?;
        let history = ToastNotificationManager::History()?;
        let board = BOARDS.fetch_add(1, Ordering::Relaxed);
        let group = format!("{}-{board}", std::process::id());
        let folder = std::env::temp_dir().join(format!("uwui-notifications.{identity}"));
        // What a start that ended badly left would do nothing if pressed.
        let left = |group: &str| {
            let removed = history.RemoveGroupWithId(&HSTRING::from(group), &name);
            if let Err(error) = removed {
                tracing::debug!(%error, "Windows had none of a former start's notifications");
            }
        };
        let images = Images::open(&folder, &group, left)
            .inspect_err(|error| tracing::warn!(%error, "the notifications show no image"))
            .ok();
        Ok(Self {
            name,
            group: group.into(),
            notifier,
            history,
            images,
            toasts: HashMap::new(),
        })
    }

    /// Shows `asked` at `place`, whose presses are told to `shared` as those of `ask`.
    pub(super) fn show(
        &mut self,
        place: u32,
        ask: u64,
        asked: &Asked,
        shared: &Arc<Shared>,
    ) -> Result<()> {
        let image = match (&asked.image, &self.images) {
            (Some(image), Some(images)) => images
                .write(ask, image)
                .inspect_err(|error| tracing::warn!(%error, "a notification shows no image"))
                .ok(),
            _ => None,
        };
        match self.give(place, ask, asked, image.as_deref(), shared) {
            Ok(held) => {
                let toast = Toast { _held: held, image };
                if let Some(former) = self.toasts.insert(place, toast) {
                    former.end();
                }
                Ok(())
            }
            Err(error) => {
                image.as_deref().map(delete);
                Err(error)
            }
        }
    }

    fn give(
        &self,
        place: u32,
        ask: u64,
        asked: &Asked,
        image: Option<&Path>,
        shared: &Arc<Shared>,
    ) -> Result<ToastNotification> {
        let document = XmlDocument::new()?;
        document.LoadXml(&HSTRING::from(written(asked, image)))?;
        let toast = ToastNotification::CreateToastNotification(&document)?;
        toast.SetTag(&HSTRING::from(place.to_string()))?;
        toast.SetGroup(&self.group)?;
        // The program does not run after it.
        toast.SetExpiresOnReboot(true)?;

        let told = Arc::clone(shared);
        toast.Activated(&TypedEventHandler::new(
            move |_, pressed: Ref<IInspectable>| {
                let pressed = pressed.ok()?.cast::<ToastActivatedEventArgs>()?;
                come_forward();
                told.press(ask, &pressed.Arguments()?.to_string_lossy());
                Ok(())
            },
        ))?;
        let told = Arc::clone(shared);
        toast.Dismissed(&TypedEventHandler::new(
            move |_, dismissed: Ref<ToastDismissedEventArgs>| {
                // After a while without the person, it waits for them in the notification centre.
                if dismissed.ok()?.Reason()? == ToastDismissalReason::UserCanceled {
                    told.leave(ask);
                }
                Ok(())
            },
        ))?;
        let told = Arc::clone(shared);
        toast.Failed(&TypedEventHandler::new(
            move |_, failed: Ref<ToastFailedEventArgs>| {
                let error = failed.ok()?.ErrorCode()?;
                tracing::warn!(%error, "Windows does not show a notification that it took");
                told.leave(ask);
                Ok(())
            },
        ))?;
        self.notifier.Show(&toast)?;
        Ok(toast)
    }

    /// Takes back what shows at `place`.
    pub(super) fn remove(&mut self, place: u32) {
        let tag = HSTRING::from(place.to_string());
        let removed = (self.history).RemoveGroupedTagWithId(&tag, &self.group, &self.name);
        if let Err(error) = removed {
            // One that was pressed is gone already.
            tracing::debug!(%error, "Windows had no such notification");
        }
        if let Some(toast) = self.toasts.remove(&place) {
            toast.end();
        }
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        if let Err(error) = self.history.RemoveGroupWithId(&self.group, &self.name) {
            tracing::debug!(%error, "Windows had no notification to withdraw");
        }
    }
}

impl Toast {
    /// Windows shows it no more.
    fn end(self) {
        self.image.as_deref().map(delete);
    }
}

fn delete(image: &Path) {
    if let Err(error) = fs::remove_file(image) {
        // It goes with the folder.
        tracing::debug!(%error, "the image of a notification stays for now");
    }
}

/// Why nothing shows.
pub(super) fn refusal(error: windows::core::Error) -> NotificationError {
    // A Windows without its shell, as a server's core, or whose service of notifications does not run.
    if [REGDB_E_CLASSNOTREG, WPN_E_PLATFORM_UNAVAILABLE].contains(&error.code()) {
        return NotificationError::Unavailable;
    }
    NotificationError::Refused(Box::new(error))
}

/// Tells Windows that `identity` is a program that a person knows as `program`, until their session ends, unless an installer or
/// another start did.
fn introduce(identity: &Identity, program: &str) -> Result<()> {
    // Every program's: it stays, or no installer could write there for as long as the session lasts, since what holds nothing but
    // what ends with it takes nothing else.
    create(&HSTRING::from(PROGRAMS), REG_OPTION_NON_VOLATILE)?;
    let key = HSTRING::from(format!(r"{PROGRAMS}\{identity}"));
    create(&key, REG_OPTION_VOLATILE)?;
    let program = if program.is_empty() {
        identity.as_str()
    } else {
        program
    };
    set(&key, w!("DisplayName"), program)
}

/// Has `key` hold `text` under `name`, unless it holds one.
fn set(key: &HSTRING, name: PCWSTR, text: &str) -> Result<()> {
    #[expect(unsafe_code, reason = "a call of Win32")]
    // SAFETY: texts ended by a null, that outlive the call, which is asked for nothing but whether there is a value.
    let known = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_SZ,
            None,
            None,
            None,
        )
    };
    if known != ERROR_FILE_NOT_FOUND {
        return known.ok();
    }
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let bytes = u32::try_from(size_of_val(&*text)).unwrap_or(u32::MAX);
    #[expect(unsafe_code, reason = "a call of Win32")]
    // SAFETY: as above, then a live text ended by a null, of as many bytes as said.
    let set = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            REG_SZ.0,
            Some(text.as_ptr().cast()),
            bytes,
        )
    };
    set.ok()
}

/// Has the person's registry hold `key`.
fn create(key: &HSTRING, lasting: REG_OPEN_CREATE_OPTIONS) -> Result<()> {
    let mut made = HKEY::default();
    #[expect(unsafe_code, reason = "calls of Win32")]
    // SAFETY: a text ended by a null, that outlives the call, and a live place for the handle, which is closed once, if it was made.
    let created: WIN32_ERROR = unsafe {
        let created = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key,
            None,
            None,
            lasting,
            KEY_WRITE,
            None,
            &raw mut made,
            None,
        );
        if created.is_ok() {
            let _ = RegCloseKey(made);
        }
        created
    };
    created.ok()
}

/// Has Windows let the program come to the front, for a press that it has just told of.
///
/// Windows lends that right to the process that had the last input, and the press went to its shell's: without this, it refuses each
/// time, to a class of COM's that it calls for the press too. A key that is none, pressed and let go, counts as an input and
/// writes nothing; Chrome does the same
/// ([its reason](https://chromium.googlesource.com/chromium/src/+/lkgr/chrome/notification_helper/notification_activator.cc)).
fn come_forward() {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let keys = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    let size = i32::try_from(size_of::<INPUT>()).unwrap_or_default();
    #[expect(unsafe_code, reason = "a call of Win32")]
    // SAFETY: a live list of whole structures, whose size is said.
    let sent = unsafe { SendInput(&keys, size) };
    if sent == 0 {
        tracing::debug!("Windows may not let the program come to the front for a press");
    }
}

/// `asked` as [Windows reads it](https://learn.microsoft.com/en-us/uwp/schemas/tiles/toastschema/schema-root), its image in the
/// file `image`.
pub(super) fn written(asked: &Asked, image: Option<&Path>) -> String {
    let mut xml = format!(
        r#"<toast launch=""><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text>"#,
        escaped(&asked.title),
        escaped(&asked.text),
    );
    // Writing to a text never fails.
    if let Some(image) = image {
        let _ = write!(
            xml,
            r#"<image placement="appLogoOverride" src="{}"/>"#,
            escaped(&image.to_string_lossy())
        );
    }
    xml.push_str("</binding></visual><actions>");
    for (place, label) in asked.labels.iter().enumerate() {
        let label = escaped(label);
        let _ = write!(xml, r#"<action content="{label}" arguments="{place}"/>"#);
    }
    xml.push_str("</actions></toast>");
    xml
}

/// The files of the images, which Windows reads by itself.
///
/// Each start has a folder, and a file in it held open: another start finds by it which folders were left by one that ended badly.
pub(super) struct Images {
    folder: PathBuf,
    held: Option<File>,
}

/// The file held open.
const HELD: &str = "held";

impl Images {
    /// The folder `mine` in `all`, once those that nobody holds are gone: `left` is told of each.
    pub(super) fn open(all: &Path, mine: &str, left: impl Fn(&str)) -> io::Result<Self> {
        fs::create_dir_all(all)?;
        for each in fs::read_dir(all)? {
            let each = each?;
            match fs::remove_file(each.path().join(HELD)) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                // Its program runs.
                Err(_) => continue,
            }
            left(&each.file_name().to_string_lossy());
            if let Err(error) = fs::remove_dir_all(each.path()) {
                tracing::debug!(%error, "the images of a former start stay");
            }
        }
        let folder = all.join(mine);
        let hold = || {
            fs::create_dir_all(&folder)?;
            // Shared with nobody, it is not deleted while it is open.
            let mut options = OpenOptions::new();
            options
                .write(true)
                .create(true)
                .truncate(true)
                .share_mode(0);
            options.open(folder.join(HELD))
        };
        // Another start that came between the two took the folder for one left.
        let held = hold().or_else(|_| hold())?;
        Ok(Self {
            folder,
            held: Some(held),
        })
    }

    /// The file of `image`, that of the notification `ask`: another for each, since Windows may keep what it read of a former.
    fn write(&self, ask: u64, image: &Image) -> io::Result<PathBuf> {
        let path = self.folder.join(format!("{ask}.bmp"));
        fs::write(&path, bitmap(image))?;
        Ok(path)
    }
}

impl Drop for Images {
    fn drop(&mut self) {
        self.held = None;
        if let Err(error) = fs::remove_dir_all(&self.folder) {
            tracing::debug!(%error, "the images of the notifications stay until the next start");
        }
    }
}

/// `image` as a file that Windows reads with its opacity: a bitmap of 32 bits a pixel, from the top
/// ([`BITMAPV5HEADER`](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-bitmapv5header)).
pub(super) fn bitmap(image: &Image) -> Vec<u8> {
    const FILE: u32 = 14;
    const HEADER: u32 = 124;
    const FROM_THE_FILE_S_START: u32 = FILE + HEADER;
    /// `BI_BITFIELDS`: the masks say where each colour is.
    const MASKED: u32 = 3;
    const MASKS: [u32; 4] = [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000];
    /// `LCS_sRGB`.
    const SRGB: u32 = 0x7352_4742;
    /// `LCS_GM_IMAGES`.
    const PERCEPTUAL: u32 = 4;

    // At most 256 KiB.
    let bytes = image.width * image.height * 4;
    let mut file = Vec::with_capacity((FROM_THE_FILE_S_START + bytes) as usize);
    file.extend_from_slice(b"BM");
    let mut words = |all: &[u32]| all.iter().for_each(|each| file.extend(each.to_le_bytes()));
    words(&[FROM_THE_FILE_S_START + bytes, 0, FROM_THE_FILE_S_START]);
    // A height below zero is one from the top. Then one plane, of 32 bits.
    words(&[
        HEADER,
        image.width,
        image.height.wrapping_neg(),
        1 | 32 << 16,
        MASKED,
        bytes,
    ]);
    // No resolution, no palette.
    words(&[0; 4]);
    words(&MASKS);
    words(&[SRGB]);
    // The ends of the colours and their curves, which sRGB has of its own.
    words(&[0; 12]);
    // No profile.
    words(&[PERCEPTUAL, 0, 0, 0]);
    let pixels = image.pixels.as_chunks::<4>().0;
    file.extend(
        pixels
            .iter()
            .flat_map(|&[red, green, blue, opacity]| [blue, green, red, opacity]),
    );
    file
}
