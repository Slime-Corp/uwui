use std::error::Error;

use uwui::action::ActionKind;
use uwui::tree::{Children, Element, Role, Ui};
use uwui_desktop::{App, Windows};

use crate::common::{Acts, Part, page, row};
use crate::fault;

const RATED: [&str; 2] = ["Food", "Service"];

/// A star pressed: which rating, and how many stars, from 1.
#[derive(Clone, PartialEq)]
struct Star(usize, u32);

#[derive(Default)]
pub struct Program {
    part: Part<Star>,
    ratings: [Option<u32>; 2],
    told: bool,
}

impl App for Program {
    fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
        self.part = Part::window(ui);
        self.build(ui);
        Ok(())
    }

    fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
        for action in ui.take_actions() {
            let (Some(Star(rated, stars)), ActionKind::Press) =
                (self.part.act(action.element), action.kind)
            else {
                continue;
            };
            let again = self.ratings[rated] == Some(stars) && !fault("the star chosen stays so");
            let rating = (!again).then_some(stars);
            if fault("the two ratings share their value") {
                self.ratings = [rating; 2];
            }
            self.ratings[rated] = rating;
            self.part.changed();
        }
        self.build(ui);
    }
}

/// The widget: five stars, `rating` of them filled.
fn stars(children: &mut Children<'_>, acts: &mut Acts<Star>, place: usize, rating: Option<u32>) {
    let group = row().role(Role::RadioGroup).named(RATED[place]);
    children.add("stars", group, |children| {
        for star in 1..=5 {
            let name = match star {
                1 => "1 star".to_owned(),
                stars => format!("{stars} stars"),
            };
            let shape = if rating >= Some(star) { "*" } else { "-" };
            let button = if fault("the stars take no focus") {
                Element::label(shape)
            } else {
                Element::button(shape)
            };
            let button = button.role(Role::RadioButton).named(name);
            acts.push((
                children.add(u64::from(star), button, |_| {}),
                Star(place, star),
            ));
        }
    });
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let ratings = self.ratings;
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                for (place, rating) in ratings.into_iter().enumerate() {
                    children.add(RATED[place], row(), |children| {
                        stars(children, acts, place, rating);
                        let told = match rating {
                            Some(rating) => format!("{}: {rating} of 5", RATED[place]),
                            None => format!("{}: not rated", RATED[place]),
                        };
                        children.add("told", Element::label(told), |_| {});
                    });
                }
                let given: Vec<f64> = ratings.into_iter().flatten().map(f64::from).collect();
                let average = if given.is_empty() {
                    "Average: none".to_owned()
                } else {
                    format!(
                        "Average: {:.1}",
                        given.iter().sum::<f64>() / given.len() as f64
                    )
                };
                children.add("average", Element::label(average), |_| {});
            });
        });
        let first = !std::mem::replace(&mut self.told, true);
        if fault("the stars are never told checked")
            || (fault("the state is given at the first build alone") && !first)
        {
            return;
        }
        for (place, rating) in ratings.into_iter().enumerate() {
            for star in 1..=5 {
                let button = self.part.doing(|act| *act == Star(place, star));
                if let Some(button) = button {
                    let state = ui.state(button).unwrap_or_default();
                    ui.set_state(button, state.checked(rating == Some(star)));
                }
            }
        }
    }
}
