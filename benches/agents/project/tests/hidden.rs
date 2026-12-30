//! The hidden tests of a task, on the program that an agent wrote. Laid in its project once it is done.

mod hidden;

use uwui_desktop::testing::{self, Role, Tested, Windowless};

type App = Tested<Windowless<program::Program>>;

fn open() -> App {
    testing::open(
        program::look::look(),
        program::window(),
        program::Program::default(),
    )
}
