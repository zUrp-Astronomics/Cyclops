//! The OST-lite measurement image's program, `cyclops-ostlite-bench` (#499): what OST, with its
//! series on the upstream commit and reduced to the modules navigator and focus, costs on the Pi
//! Zero 2 W beside Cyclops's camera stack (`4_Firmware/image/README.md`, "The OST-lite measurement
//! image"). Played at boot, without a gesture of the human, then served; never in the product.
//!
//! - [`reading`]: what `/proc` says of the system and of every process;
//! - [`ws`]: a minimal WebSocket client of OST's protocol, `DU` and `SV`;
//! - [`solveloop`]: cyclops-solve in a loop, on synthetic frames or the sensor's;
//! - [`states`]: the states (a) to (e), in their order;
//! - [`solver`]: the solver's process, `ostsolverhost`, proved apart from the states;
//! - [`report`]: what a run says, as text and JSON;
//! - [`site`]: the runs on the card, their page, and OST's web front.

pub mod reading;
pub mod report;
pub mod site;
pub mod solveloop;
pub mod solver;
pub mod states;
pub mod ws;
