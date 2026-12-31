//! Every case of the contract, between the two stand-ins.

use uwui_hosting::stand_in::{StandInGuest, StandInHost};
use uwui_hosting::watch::Watched;

uwui_hosting::contract_cases!(StandInHost<Watched<StandInGuest>>, StandInGuest);
