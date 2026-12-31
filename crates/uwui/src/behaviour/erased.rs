//! A behaviour whose type is erased, which an element holds.

use std::any::Any;
use std::fmt;
use std::rc::Rc;

use super::{
    Act, ActCx, Behaviour, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec, LaidCx, Lent,
    MeaningCx, MeasureCx, Measured, MountCx, Refused, Room,
    trial::{called, of_act, of_event},
};
use crate::drops::Contained;

/// The state of a behaviour, as the tree keeps it.
pub(crate) type StateBox = Box<dyn Any>;

/// [`Behaviour`]'s calls, its types erased. `written` is set by a call that wrote the state.
pub(crate) trait Erased: fmt::Debug {
    fn kind(&self) -> &'static KindSpec;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn cloned(&self) -> Rc<dyn Erased>;
    fn same(&self, other: &dyn Erased) -> bool;
    fn mount(&self, cx: &mut MountCx<'_>) -> StateBox;
    fn given(&self, state: &mut dyn Any, written: &mut bool, cx: &mut GivenCx<'_>);
    fn measure(&self, state: &dyn Any, room: Room, cx: &mut MeasureCx<'_>) -> Measured;
    fn laid_out(&self, state: &mut dyn Any, written: &mut bool, cx: &mut LaidCx<'_>);
    fn draw(&self, state: &dyn Any, cx: &mut DrawCx<'_>);
    fn meaning(&self, state: &dyn Any, cx: &mut MeaningCx<'_>);
    fn input(
        &self,
        state: &mut dyn Any,
        written: &mut bool,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled;
    fn act(
        &self,
        state: &mut dyn Any,
        written: &mut bool,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused>;
    fn unmount(&self, state: &mut dyn Any, cx: &mut ActCx<'_>);
}

const OF_ITS_KIND: &str = "the state that the same behaviour made";

fn read<B: Behaviour>(state: &dyn Any) -> &B::State {
    state.downcast_ref().expect(OF_ITS_KIND)
}

fn lent<'a, B: Behaviour>(state: &'a mut dyn Any, written: &'a mut bool) -> Lent<'a, B::State> {
    Lent::new(state.downcast_mut().expect(OF_ITS_KIND), written)
}

impl<B: Behaviour> Erased for B {
    fn kind(&self) -> &'static KindSpec {
        B::KIND
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn cloned(&self) -> Rc<dyn Erased> {
        Rc::new(self.clone())
    }

    fn same(&self, other: &dyn Erased) -> bool {
        other.as_any().downcast_ref::<B>() == Some(self)
    }

    fn mount(&self, cx: &mut MountCx<'_>) -> StateBox {
        called(|| "mount");
        Box::new(Behaviour::mount(self, cx))
    }

    fn given(&self, state: &mut dyn Any, written: &mut bool, cx: &mut GivenCx<'_>) {
        Behaviour::given(self, &mut lent::<B>(state, written), cx);
        called(|| "given");
    }

    fn measure(&self, state: &dyn Any, room: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let measured = Behaviour::measure(self, read::<B>(state), room, cx);
        called(|| "measure");
        measured
    }

    fn laid_out(&self, state: &mut dyn Any, written: &mut bool, cx: &mut LaidCx<'_>) {
        Behaviour::laid_out(self, &mut lent::<B>(state, written), cx);
        called(|| "laid_out");
    }

    fn draw(&self, state: &dyn Any, cx: &mut DrawCx<'_>) {
        Behaviour::draw(self, read::<B>(state), cx);
        called(|| "draw");
    }

    fn meaning(&self, state: &dyn Any, cx: &mut MeaningCx<'_>) {
        Behaviour::meaning(self, read::<B>(state), cx);
        called(|| "meaning");
    }

    fn input(
        &self,
        state: &mut dyn Any,
        written: &mut bool,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        let handled = Behaviour::input(self, &mut lent::<B>(state, written), event, cx);
        called(|| of_event(event));
        handled
    }

    fn act(
        &self,
        state: &mut dyn Any,
        written: &mut bool,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        let done = Behaviour::act(self, &mut lent::<B>(state, written), act, cx);
        called(|| of_act(act));
        done
    }

    fn unmount(&self, state: &mut dyn Any, cx: &mut ActCx<'_>) {
        Behaviour::unmount(self, &mut lent::<B>(state, &mut false), cx);
        called(|| "unmount");
    }
}

/// A behaviour, whatever its type, as an element holds it
/// ([`Element::behaviour`](crate::tree::Element::behaviour)).
#[derive(Clone)]
pub struct AnyBehaviour(pub(crate) Contained<Rc<dyn Erased>>);

impl AnyBehaviour {
    pub(crate) fn new(behaviour: impl Behaviour) -> Self {
        Self(Contained::new(Rc::new(behaviour)))
    }

    /// Its kind.
    pub fn kind(&self) -> &'static KindSpec {
        self.0.kind()
    }

    /// Its description, for one of the type `B`.
    pub fn description<B: Behaviour>(&self) -> Option<&B> {
        self.0.as_any().downcast_ref()
    }

    /// Its description, to change without changing that of an element which shares it; none for one of
    /// another type than `B`.
    pub(crate) fn description_mut<B: Behaviour>(&mut self) -> Option<&mut B> {
        if Rc::get_mut(&mut self.0).is_none() {
            self.0 = Contained::new(self.0.cloned());
        }
        Rc::get_mut(&mut self.0)?.as_any_mut().downcast_mut()
    }

    /// Whether `other` is of the same type: the state of the one holds for the other.
    pub(crate) fn same_type(&self, other: &Self) -> bool {
        self.0.as_any().type_id() == other.0.as_any().type_id()
    }
}

impl PartialEq for AnyBehaviour {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0) || self.0.same(&**other.0)
    }
}

impl fmt::Debug for AnyBehaviour {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
