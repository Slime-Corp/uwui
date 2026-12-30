//! Everything in uwui-x11's messages, for the tests that leave nothing out.
//!
//! Written by `crates/uwui-x11-generator`: change the generator, never this file.
#![allow(unused_macros, reason = "each test uses those it needs")]

/// Gives the macro of this name every type that is read from bytes.
macro_rules! every_read {
    ($does:ident) => {
        $does! {
        bigreq::EnableReply,
        composite::QueryVersionReply,
        res::ClientIdSpec,
        res::ClientIdValue,
        res::QueryClientIdsReply,
        res::QueryVersionReply,
        sync::AlarmNotify,
        sync::InitializeReply,
        sync::Int64,
        xc_misc::GetVersionReply,
        xc_misc::GetXidRangeReply,
        xfixes::QueryVersionReply,
        xfixes::SelectionNotify,
        xproto::CirculateNotify,
        xproto::CirculateRequest,
        xproto::ClientMessage,
        xproto::ClientMessageData,
        xproto::ConfigureNotify,
        xproto::ConfigureRequest,
        xproto::CreateNotify,
        xproto::Depth,
        xproto::DestroyNotify,
        xproto::Format,
        xproto::GetAtomNameReply,
        xproto::GetInputFocusReply,
        xproto::GetPropertyReply,
        xproto::GetSelectionOwnerReply,
        xproto::InternAtomReply,
        xproto::KeymapNotify,
        xproto::MapNotify,
        xproto::MapRequest,
        xproto::PropertyNotify,
        xproto::QueryExtensionReply,
        xproto::ReparentNotify,
        xproto::Screen,
        xproto::SelectionClear,
        xproto::SelectionNotify,
        xproto::SelectionRequest,
        xproto::Setup,
        xproto::SetupAuthenticate,
        xproto::SetupFailed,
        xproto::SetupRequest,
        xproto::UnmapNotify,
        xproto::Visualtype,
        }
    };
}

/// Gives the macro of this name every type of these that is written too.
macro_rules! every_written {
    ($does:ident) => {
        $does! {
        res::ClientIdSpec,
        res::ClientIdValue,
        sync::Int64,
        xproto::ClientMessageData,
        xproto::Depth,
        xproto::Format,
        xproto::Screen,
        xproto::Setup,
        xproto::SetupAuthenticate,
        xproto::SetupFailed,
        xproto::SetupRequest,
        xproto::Visualtype,
        }
    };
}

/// Gives the macro of this name every type of a request.
macro_rules! every_request {
    ($does:ident) => {
        $does! {
        bigreq::Enable,
        composite::QueryVersion,
        composite::RedirectSubwindows,
        res::QueryClientIds,
        res::QueryVersion,
        sync::CreateAlarm,
        sync::DestroyAlarm,
        sync::Initialize,
        sync::SetCounter,
        xc_misc::GetVersion,
        xc_misc::GetXidRange,
        xfixes::QueryVersion,
        xfixes::SelectSelectionInput,
        xfixes::SetClientDisconnectMode,
        xproto::ChangeProperty,
        xproto::ChangeWindowAttributes,
        xproto::ConfigureWindow,
        xproto::ConvertSelection,
        xproto::CreateWindow,
        xproto::DeleteProperty,
        xproto::DestroyWindow,
        xproto::GetAtomName,
        xproto::GetInputFocus,
        xproto::GetProperty,
        xproto::GetSelectionOwner,
        xproto::InternAtom,
        xproto::KillClient,
        xproto::MapWindow,
        xproto::QueryExtension,
        xproto::SendEvent,
        xproto::SetInputFocus,
        xproto::SetSelectionOwner,
        xproto::UnmapWindow,
        }
    };
}

/// Gives the macro of this name every type of a request that has an answer.
macro_rules! every_question {
    ($does:ident) => {
        $does! {
        bigreq::Enable,
        composite::QueryVersion,
        res::QueryClientIds,
        res::QueryVersion,
        sync::Initialize,
        xc_misc::GetVersion,
        xc_misc::GetXidRange,
        xfixes::QueryVersion,
        xproto::GetAtomName,
        xproto::GetInputFocus,
        xproto::GetProperty,
        xproto::GetSelectionOwner,
        xproto::InternAtom,
        xproto::QueryExtension,
        }
    };
}

/// Gives the macro of this name every type of a request that has none.
macro_rules! every_order {
    ($does:ident) => {
        $does! {
        composite::RedirectSubwindows,
        sync::CreateAlarm,
        sync::DestroyAlarm,
        sync::SetCounter,
        xfixes::SelectSelectionInput,
        xfixes::SetClientDisconnectMode,
        xproto::ChangeProperty,
        xproto::ChangeWindowAttributes,
        xproto::ConfigureWindow,
        xproto::ConvertSelection,
        xproto::CreateWindow,
        xproto::DeleteProperty,
        xproto::DestroyWindow,
        xproto::KillClient,
        xproto::MapWindow,
        xproto::SendEvent,
        xproto::SetInputFocus,
        xproto::SetSelectionOwner,
        xproto::UnmapWindow,
        }
    };
}

/// Gives the macro of this name every module of an extension.
macro_rules! every_extension {
    ($does:ident) => {
        $does! {
        bigreq,
        composite,
        res,
        sync,
        xc_misc,
        xfixes,
        }
    };
}

/// Gives the macro of this name every module that has errors, with their names.
macro_rules! every_error {
($does:ident) => {
$does! {
sync: COUNTER ALARM,
xfixes: BAD_REGION,
xproto: REQUEST VALUE WINDOW PIXMAP ATOM CURSOR FONT MATCH DRAWABLE ACCESS ALLOC COLORMAP G_CONTEXT ID_CHOICE NAME LENGTH IMPLEMENTATION,
}
};
}

/// Gives the macro of this name every enumeration that is a type, with its values.
macro_rules! every_enumeration {
($does:ident) => {
$does! {
composite::Redirect: AUTOMATIC MANUAL,
res::ClientIdMask: CLIENT_XID LOCAL_CLIENT_PID,
sync::Alarmstate: ACTIVE INACTIVE DESTROYED,
sync::Testtype: POSITIVE_TRANSITION NEGATIVE_TRANSITION POSITIVE_COMPARISON NEGATIVE_COMPARISON,
sync::Valuetype: ABSOLUTE RELATIVE,
xfixes::ClientDisconnectFlags: DEFAULT TERMINATE,
xfixes::SelectionEvent: SET_SELECTION_OWNER SELECTION_WINDOW_DESTROY SELECTION_CLIENT_CLOSE,
xfixes::SelectionEventMask: SET_SELECTION_OWNER SELECTION_WINDOW_DESTROY SELECTION_CLIENT_CLOSE,
xproto::BackingStore: NOT_USEFUL WHEN_MAPPED ALWAYS,
xproto::ConfigWindow: X Y WIDTH HEIGHT BORDER_WIDTH SIBLING STACK_MODE,
xproto::EventMask: NO_EVENT KEY_PRESS KEY_RELEASE BUTTON_PRESS BUTTON_RELEASE ENTER_WINDOW LEAVE_WINDOW POINTER_MOTION POINTER_MOTION_HINT BUTTON1_MOTION BUTTON2_MOTION BUTTON3_MOTION BUTTON4_MOTION BUTTON5_MOTION BUTTON_MOTION KEYMAP_STATE EXPOSURE VISIBILITY_CHANGE STRUCTURE_NOTIFY RESIZE_REDIRECT SUBSTRUCTURE_NOTIFY SUBSTRUCTURE_REDIRECT FOCUS_CHANGE PROPERTY_CHANGE COLOR_MAP_CHANGE OWNER_GRAB_BUTTON,
xproto::Gravity: BIT_FORGET WIN_UNMAP NORTH_WEST NORTH NORTH_EAST WEST CENTER EAST SOUTH_WEST SOUTH SOUTH_EAST STATIC,
xproto::ImageOrder: LSB_FIRST MSB_FIRST,
xproto::InputFocus: NONE POINTER_ROOT PARENT FOLLOW_KEYBOARD,
xproto::Place: ON_TOP ON_BOTTOM,
xproto::PropMode: REPLACE PREPEND APPEND,
xproto::Property: NEW_VALUE DELETE,
xproto::StackMode: ABOVE BELOW TOP_IF BOTTOM_IF OPPOSITE,
xproto::VisualClass: STATIC_GRAY GRAY_SCALE STATIC_COLOR PSEUDO_COLOR TRUE_COLOR DIRECT_COLOR,
xproto::WindowClass: COPY_FROM_PARENT INPUT_OUTPUT INPUT_ONLY,
}
};
}

/// Gives the macro of this name every enumeration that is a module, with its numbers.
macro_rules! every_module {
($does:ident) => {
$does! {
xproto::atom: NONE ANY PRIMARY SECONDARY ARC ATOM BITMAP CARDINAL COLORMAP CURSOR CUT_BUFFER0 CUT_BUFFER1 CUT_BUFFER2 CUT_BUFFER3 CUT_BUFFER4 CUT_BUFFER5 CUT_BUFFER6 CUT_BUFFER7 DRAWABLE FONT INTEGER PIXMAP POINT RECTANGLE RESOURCE_MANAGER RGB_COLOR_MAP RGB_BEST_MAP RGB_BLUE_MAP RGB_DEFAULT_MAP RGB_GRAY_MAP RGB_GREEN_MAP RGB_RED_MAP STRING VISUALID WINDOW WM_COMMAND WM_HINTS WM_CLIENT_MACHINE WM_ICON_NAME WM_ICON_SIZE WM_NAME WM_NORMAL_HINTS WM_SIZE_HINTS WM_ZOOM_HINTS MIN_SPACE NORM_SPACE MAX_SPACE END_SPACE SUPERSCRIPT_X SUPERSCRIPT_Y SUBSCRIPT_X SUBSCRIPT_Y UNDERLINE_POSITION UNDERLINE_THICKNESS STRIKEOUT_ASCENT STRIKEOUT_DESCENT ITALIC_ANGLE X_HEIGHT QUAD_WIDTH WEIGHT POINT_SIZE RESOLUTION COPYRIGHT NOTICE FONT_NAME FAMILY_NAME FULL_NAME CAP_HEIGHT WM_CLASS WM_TRANSIENT_FOR,
xproto::back_pixmap: NONE PARENT_RELATIVE,
xproto::colormap: NONE,
xproto::cursor: NONE,
xproto::get_property_type: ANY,
xproto::kill: ALL_TEMPORARY,
xproto::pixmap: NONE,
xproto::send_event_dest: POINTER_WINDOW ITEM_FOCUS,
xproto::time: CURRENT_TIME,
xproto::window: NONE,
}
};
}
