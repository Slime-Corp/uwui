//! Selections, by which programs copy and paste: owned, watched, asked for and given.

use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{self as theirs, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::ours::xproto::{self, atom};
use crate::ours::{Event, xfixes};
use crate::twins::{Came, Twins};

fn window(connection: &RustConnection) -> u32 {
    let window = connection.generate_id().unwrap();
    let root = connection.setup().roots[0].root;
    let class = theirs::WindowClass::INPUT_ONLY;
    let made = connection.create_window(
        0,
        window,
        root,
        0,
        0,
        1,
        1,
        0,
        class,
        0,
        &Default::default(),
    );
    made.unwrap().check().unwrap();
    window
}

fn own(twins: &mut Twins) -> u32 {
    let wid = twins.new_id();
    twins.send(&xproto::CreateWindow {
        depth: 0,
        wid,
        parent: twins.screen.root,
        x: 0,
        y: 0,
        width: 1,
        height: 1,
        border_width: 0,
        class: xproto::WindowClass::INPUT_ONLY,
        visual: 0,
        value_list: Default::default(),
    });
    wid
}

#[test]
fn a_selection_changes_hands() {
    let mut twins = Twins::start();
    let mine = own(&mut twins);
    let selection = atom::PRIMARY;
    let kinds = xfixes::SelectionEventMask::SET_SELECTION_OWNER
        | xfixes::SelectionEventMask::SELECTION_WINDOW_DESTROY;
    twins.send(&xfixes::SelectSelectionInput {
        window: mine,
        selection,
        event_mask: kinds,
    });
    let other = twins.others(window);
    let theirs_now = |twins: &mut Twins| {
        twins.others(|connection| {
            let taken = connection.set_selection_owner(other, selection, 0_u32);
            taken.unwrap().check().unwrap();
        });
    };
    theirs_now(&mut twins);
    let owner = xproto::GetSelectionOwner { selection };
    assert_eq!(twins.ask(&owner, |reply| reply.owner), Ok(other));
    twins.send(&xproto::SetSelectionOwner {
        owner: mine,
        selection,
        time: 0,
    });
    assert_eq!(twins.ask(&owner, |reply| reply.owner), Ok(mine));
    theirs_now(&mut twins);
    twins.others(|connection| {
        connection.destroy_window(other).unwrap().check().unwrap();
    });
    let came = twins.came();
    let owners = came.iter().filter_map(|came| match came {
        Came::Event(Event::XfixesSelectionNotify(event), false, _) => Some(event.owner),
        Came::Event(Event::SelectionClear(event), false, _) => {
            assert_eq!(event.owner, mine);
            None
        }
        other => panic!("{other:?}"),
    });
    assert_eq!(owners.collect::<Vec<_>>(), [other, mine, other, 0]);
    assert_eq!(came.len(), 5);
}

#[test]
fn a_selection_is_asked_for_and_given() {
    let mut twins = Twins::start();
    let mine = own(&mut twins);
    let other = twins.others(window);
    let (primary, text, property) = (atom::PRIMARY, atom::STRING, atom::CUT_BUFFER0);

    // The other program owns it, and gives it.
    twins.others(|connection| {
        let taken = connection.set_selection_owner(other, primary, 0_u32);
        taken.unwrap().check().unwrap();
    });
    twins.send(&xproto::ConvertSelection {
        requestor: mine,
        selection: primary,
        target: text,
        property,
        time: 0,
    });
    twins.others(|connection| {
        let Ok(x11rb::protocol::Event::SelectionRequest(asked)) = connection.wait_for_event()
        else {
            panic!("nothing is asked");
        };
        let replace = theirs::PropMode::REPLACE;
        let given = connection.change_property8(
            replace,
            asked.requestor,
            asked.property,
            asked.target,
            b"text",
        );
        given.unwrap().check().unwrap();
        let notify = theirs::SelectionNotifyEvent {
            response_type: theirs::SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: asked.time,
            requestor: asked.requestor,
            selection: asked.selection,
            target: asked.target,
            property: asked.property,
        };
        let none = theirs::EventMask::NO_EVENT;
        let told = connection.send_event(false, asked.requestor, none, notify);
        told.unwrap().check().unwrap();
    });
    let came = twins.came();
    let [Came::Event(Event::SelectionNotify(given), true, _)] = came[..] else {
        panic!("{came:?}");
    };
    assert_eq!((given.requestor, given.property), (mine, property));
    let read = xproto::GetProperty {
        delete: true,
        window: mine,
        property,
        type_: text,
        long_offset: 0,
        long_length: 100,
    };
    let text_read = twins.ask(&read, |reply| reply.value.to_vec());
    assert_eq!(text_read, Ok(b"text".to_vec()));

    // The other way round.
    twins.send(&xproto::SetSelectionOwner {
        owner: mine,
        selection: primary,
        time: 0,
    });
    twins.others(|connection| {
        let asked = connection.convert_selection(other, primary, text, property, 0_u32);
        asked.unwrap().check().unwrap();
    });
    let came = twins.came();
    let [Came::Event(Event::SelectionRequest(asked), false, _)] = came[..] else {
        panic!("{came:?}");
    };
    assert_eq!(
        (asked.owner, asked.requestor, asked.target),
        (mine, other, text)
    );
}
