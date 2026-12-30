//! The program used as a person uses it, without a window.

use program::{Program, look::look, window};
use uwui_desktop::testing::{self, Tested, Windowless};

fn open() -> Tested<Windowless<Program>> {
    testing::open(look(), window(), Program::default())
}

#[test]
fn it_opens() {
    assert_eq!(open().windows().len(), 1);
}
