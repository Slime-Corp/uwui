//! x11rb's types, under the names that uwui-x11 gives them.

pub mod bigreq {
    pub use x11rb_protocol::protocol::bigreq::{
        EnableReply, EnableRequest as Enable, X11_EXTENSION_NAME, X11_XML_VERSION,
    };
}

pub mod composite {
    pub use x11rb_protocol::protocol::composite::{
        QueryVersionReply, QueryVersionRequest as QueryVersion, Redirect,
        RedirectSubwindowsRequest as RedirectSubwindows, X11_EXTENSION_NAME, X11_XML_VERSION,
    };
}

pub mod res {
    pub use x11rb_protocol::protocol::res::{
        ClientIdMask, ClientIdSpec, ClientIdValue, QueryClientIdsReply,
        QueryClientIdsRequest as QueryClientIds, QueryVersionReply,
        QueryVersionRequest as QueryVersion, X11_EXTENSION_NAME, X11_XML_VERSION,
    };
}

pub mod sync {
    pub use x11rb_protocol::protocol::sync::{
        ALARMSTATE as Alarmstate, AlarmNotifyEvent as AlarmNotify,
        CreateAlarmAux as CreateAlarmValues, CreateAlarmRequest as CreateAlarm,
        DestroyAlarmRequest as DestroyAlarm, InitializeReply, InitializeRequest as Initialize,
        Int64, SetCounterRequest as SetCounter, TESTTYPE as Testtype, VALUETYPE as Valuetype,
        X11_EXTENSION_NAME, X11_XML_VERSION,
    };

    pub mod error {
        pub use x11rb_protocol::protocol::sync::{ALARM_ERROR as ALARM, COUNTER_ERROR as COUNTER};
    }
}

pub mod xc_misc {
    pub use x11rb_protocol::protocol::xc_misc::{
        GetVersionReply, GetVersionRequest as GetVersion, GetXIDRangeReply as GetXidRangeReply,
        GetXIDRangeRequest as GetXidRange, X11_EXTENSION_NAME, X11_XML_VERSION,
    };
}

pub mod xfixes {
    pub use x11rb_protocol::protocol::xfixes::{
        ClientDisconnectFlags, QueryVersionReply, QueryVersionRequest as QueryVersion,
        SelectSelectionInputRequest as SelectSelectionInput, SelectionEvent, SelectionEventMask,
        SelectionNotifyEvent as SelectionNotify,
        SetClientDisconnectModeRequest as SetClientDisconnectMode, X11_EXTENSION_NAME,
        X11_XML_VERSION,
    };

    pub mod error {
        pub use x11rb_protocol::protocol::xfixes::BAD_REGION_ERROR as BAD_REGION;
    }
}

pub mod xproto {
    pub use x11rb_protocol::protocol::xproto::{
        AtomEnum as atom, BackPixmap as back_pixmap, BackingStore,
        ChangePropertyRequest as ChangeProperty,
        ChangeWindowAttributesAux as ChangeWindowAttributesValues,
        ChangeWindowAttributesRequest as ChangeWindowAttributes,
        CirculateNotifyEvent as CirculateNotify, CirculateNotifyEvent as CirculateRequest,
        ClientMessageData, ClientMessageEvent as ClientMessage, ColormapEnum as colormap,
        ConfigWindow, ConfigureNotifyEvent as ConfigureNotify,
        ConfigureRequestEvent as ConfigureRequest, ConfigureWindowAux as ConfigureWindowValues,
        ConfigureWindowRequest as ConfigureWindow, ConvertSelectionRequest as ConvertSelection,
        CreateNotifyEvent as CreateNotify, CreateWindowAux as CreateWindowValues,
        CreateWindowRequest as CreateWindow, CursorEnum as cursor,
        DeletePropertyRequest as DeleteProperty, Depth, DestroyNotifyEvent as DestroyNotify,
        DestroyWindowRequest as DestroyWindow, EventMask, Format, GetAtomNameReply,
        GetAtomNameRequest as GetAtomName, GetInputFocusReply,
        GetInputFocusRequest as GetInputFocus, GetPropertyReply, GetPropertyRequest as GetProperty,
        GetPropertyType as get_property_type, GetSelectionOwnerReply,
        GetSelectionOwnerRequest as GetSelectionOwner, Gravity, ImageOrder, InputFocus,
        InternAtomReply, InternAtomRequest as InternAtom, KeymapNotifyEvent as KeymapNotify,
        Kill as kill, KillClientRequest as KillClient, MapNotifyEvent as MapNotify,
        MapRequestEvent as MapRequest, MapWindowRequest as MapWindow, PixmapEnum as pixmap, Place,
        PropMode, Property, PropertyNotifyEvent as PropertyNotify, QueryExtensionReply,
        QueryExtensionRequest as QueryExtension, ReparentNotifyEvent as ReparentNotify, Screen,
        SelectionClearEvent as SelectionClear, SelectionNotifyEvent as SelectionNotify,
        SelectionRequestEvent as SelectionRequest, SendEventDest as send_event_dest,
        SendEventRequest as SendEvent, SetInputFocusRequest as SetInputFocus,
        SetSelectionOwnerRequest as SetSelectionOwner, Setup, SetupAuthenticate, SetupFailed,
        SetupRequest, StackMode, Time as time, UnmapNotifyEvent as UnmapNotify,
        UnmapWindowRequest as UnmapWindow, VisualClass, Visualtype, WindowClass,
        WindowEnum as window,
    };

    pub mod error {
        pub use x11rb_protocol::protocol::xproto::{
            ACCESS_ERROR as ACCESS, ALLOC_ERROR as ALLOC, ATOM_ERROR as ATOM,
            COLORMAP_ERROR as COLORMAP, CURSOR_ERROR as CURSOR, DRAWABLE_ERROR as DRAWABLE,
            FONT_ERROR as FONT, G_CONTEXT_ERROR as G_CONTEXT, ID_CHOICE_ERROR as ID_CHOICE,
            IMPLEMENTATION_ERROR as IMPLEMENTATION, LENGTH_ERROR as LENGTH, MATCH_ERROR as MATCH,
            NAME_ERROR as NAME, PIXMAP_ERROR as PIXMAP, REQUEST_ERROR as REQUEST,
            VALUE_ERROR as VALUE, WINDOW_ERROR as WINDOW,
        };
    }
}
