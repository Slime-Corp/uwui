# What ties a program to the system

**The owner decided on 2026-12-31:** the five steps below, one function after the other; a crate for each function, on a common one, where this framing advised a single crate; `unsafe` in the Windows part
alone of the crate that needs it, from S1. The rest was drafted, then attacked by a second reader. What a step settles goes to [the page of rules](../rules/system.md), and this file goes with the last step.

**Where it stands:** S1 to S4 are done: [the system's rules](../rules/system.md), [one instance's](../rules/one-instance.md), [the notifications'](../rules/notifications.md). S5 is taken on 2026-12-31, on the branch `tray`.

- **Goal.** A program on uwui chooses files, runs once, notifies and sits in the tray, in the same way on Linux and Windows, without a line for one system.
- **Out of scope.** The adapter for tokio, dragging between programs, links, a start with the session, settings kept, a badge on the program's icon.
- **First user.** Pluto, whose client on egui starts `notify-send` and a thread for each notification, blocks a thread for each dialog (`rfd`), hands links to the program that runs through a socket
  of its own, and has no tray. For its client on uwui it asks [more](https://github.com/Slime-Corp/Pluto/blob/f6c393c7/docs/uwui-needs.md): two or three buttons that tell which was pressed, a notification
  replaced in place, and withdrawn once answered elsewhere.

## The steps

Each is merged alone, with Linux and Windows both: an interface shaped by one system would be broken by the second.

| # | Step | Linux | Windows | *Done when* |
|---|---|---|---|---|
| S1 | The common crate, a program's identity, and files chosen: open one or several, a folder, save | the portal `FileChooser`, the identity registered first, which the portal refuses later | `IFileOpenDialog`, `IFileSaveDialog`, on a thread that ends with the dialog | a program without uwui's core gets a path; a cancel, no portal and a hostile answer are told apart |
| S2 | uwui's desktop host drives it, and brings a window to the front for a reason that comes from outside | a second socket in the loop; the activation token; the dialog over its window (`xdg_foreign`, X11's number) | the AppUserModelID; the dialog's owner | a menu's item of the example opens a dialog; a token from outside raises the window while another program has the keyboard, in Niri, KWin and Mutter; nothing wakes at rest, counted |
| S3 | One instance | a name on the session's bus, `org.freedesktop.Application` | a mutex of the session, and a message to a hidden window | a second start ends before it opens a file, a window or a GPU; the first comes to the front with what it was given; a first that is ending or hung loses no start |
| S4 | Notifications: title, text, image, buttons, replaced, withdrawn | `org.freedesktop.Notifications` | toasts, first tried without an installer | a press names its notification and its button, and brings the window to the front; another program's notification wakes nothing for long |
| S5 | The tray: an icon, a tooltip, a menu; a program that stays without a window while its icon shows | `StatusNotifierItem`, `com.canonical.dbusmenu` | `Shell_NotifyIconW`, a menu of the system's | the last window closed, the icon or a second start brings one back; the bar restarted, the icon returns |

S2, and what S3 to S5 ask of the host, touch `uwui-desktop` and `uwui-windowing`: the session of the milestone under way in Stage 1 is told before.
S3 comes before S4 and S5, which use its identity and its connection, and S5 its second way back. S5 changes [the rule](../rules/desktop.md#the-applications-windows) that ends a program with its last window.
macOS waits for [the rest of macOS](../rules/platforms.md#after-the-10), Android for Stage 5, whose notifications are Kotlin's: there, each call answers at once that the system does not offer it.

## What S5 begins with

- **uwui's host turns `uwui-system`** (`src/system.rs` in `uwui-desktop`): on Linux, what a crate asks through `System::converse` is read in the program's loop; on both systems, `System::speak` lets a crate answer once the program goes on.
- **The way to the front is there:** `Window::bring_to_front_with` takes an `ActivationToken`, which an icon pressed gives as a notification does.
- **On Linux, `uwui-notifications` is the example to follow** for a service that ends and comes back: it calls the one that it heard by its own name on the bus, and listens only while it shows something.
- **On Windows, `uwui-one-instance` has the first window never shown** (owner), on a thread of its own. The toasts needed none: Windows tells of a press on threads of its own, and `uwui-notifications` has a thread only to ask.
- **A bitmap of 32 bits keeps its transparency on Windows,** where `uwui-notifications` writes one: nothing encodes.
- **Asked of the owner first:** S5's questions, below.

## What a program sees

- **What the system tells by itself,** a button pressed, a menu's entry, a second start, comes as an event, with the token that lets a window come to the front, which the program never reads.
- **A dialog belongs to its window:** it closes with it, or when asked.
- **On Linux, no thread:** the host watches the common crate's socket in its loop, as [the preferences'](../rules/preferences.md). A program that runs once joins the bus as it starts.
- **On Windows, one thread,** from the first need of a hidden window: the icon, its menu and the second start live there, since a menu of the system's holds the thread that shows it, and would
  freeze every window. S3's has its own already; S5 says whether the tray's joins it. It sleeps in the system's wait. A thread asleep costs some 10 KB on Linux (64 idle threads of Rust's: 673 KB more); on Windows, to measure.
- **An image is pixels,** 256 a side at most, for a notification and for the tray. Linux takes them in the message, which `uwui-dbus` bounds to 4 MiB.

## What comes from outside

| From | Distrust |
|---|---|
| The bus | the holder of a service's name is asked of the bus, and it alone is believed; a request's path holds a random part; an answer is read once; the ids of a service that restarts are forgotten |
| Another start | any program of the person's may send one, and may take the name first: what is given is data, bounded, with a version, never run nor opened by the crate |
| A notification's press, a menu's entry | known here and still live, or left out; and **not proof of the person:** any program of the session may press, KDE offers a call for it |
| Words sent to a notification | escaped where the server reads markup |

So an approval given from a notification's button is weaker than one given in a window, whose [guard](../rules/agent-acts.md) nothing replaces there. Unless the owner accepts it, such a button only opens the
question. No dialog opens for an agent's press. The log names what failed, never a text nor a path.

## How it is tested

- Linux: a `dbus-daemon` for each test, where the test plays the portal, the notification server and the tray, well then badly: silent, slow, gone and back, lying, flooding, busy with another program. Never
  the person's bus.
- One instance: two starts at once; a first that ends, hangs or still starts; no bus; two versions.
- Before each step closes: real servers (the GTK portal, a notification daemon, a bar with a tray) on a bus of their own, in Yuna without a screen, with a list of what each showed.
- Windows: on GitHub's hosted machines, as an administrator. What Windows 10 and 11 show a person stays a check by hand, in [the debt](../debt.md).
- At rest: the wake-ups counted, with a notification shown and an icon in the tray.

## New for the project

- No new library: `uwui-dbus`, and `windows` and `windows-sys` with more of their features. Refused: `rfd`, `notify-rust`, `ksni`, `tray-icon`: a second client of D-Bus or GTK, and executors or threads.
- Windows never shown outside `uwui-windowing`, which the owner allowed on 2026-12-31.

## Asked of the owner when its step comes

- S4: whether a notification's button may approve. Asked on 2026-12-31; until the owner answers, it approves nothing, as [the rule](../rules/notifications.md) says.
- S5: a program that stays without a window on Linux and Windows, and what happens where no tray shows, which KDE and GNOME's extension do not tell.

## Open until Pluto

- Who joins a button to a [declared action](../rules/actions.md), which notifications are to name: the facade, most likely.
- A press that comes once the program has ended: it asks for files that an installer places, and on Linux for the portal's notifications, whose image is encoded. Flatpak's sandbox asks for that portal too.
- An answer typed in a notification, sounds, groups, how deep a menu goes, the last folder kept.
- X11's older tray (XEmbed), which this leaves out.

## Read, not tried

Everything above but S1 to S4. Sources, read on 2026-12-31: the interfaces of [xdg-desktop-portal](https://github.com/flatpak/xdg-desktop-portal/tree/main/data), the
[notifications](https://specifications.freedesktop.org/notification/latest-single/), the [tray](https://www.freedesktop.org/wiki/Specifications/StatusNotifierItem/), the sources of
[Niri](https://github.com/YaLTeR/niri/blob/main/src/handlers/mod.rs), which refuses a token made from an old press, and of KDE's, GNOME's and mako's servers, and Microsoft's pages of
[toasts](https://learn.microsoft.com/en-us/uwp/api/windows.ui.notifications.toastnotificationmanager.createtoastnotifier) and of each function named.
