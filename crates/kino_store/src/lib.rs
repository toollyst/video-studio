//! Keeps a project in a folder. Every command is in the journal before anybody says it is
//! saved, and the files of the project follow a little later. Whenever the program ends, also
//! in the middle of a write, the next one finds everything that was saved.
//!
//! Nothing here knows clocks.

// The example that the tests share calls it by its name.
#[cfg(test)]
extern crate self as kino_store;

#[cfg(test)]
mod cut;
mod disk;
mod folder;
mod journal;
mod memory;
mod parts;
mod recover;
mod store;
#[cfg(test)]
mod tests;

pub use disk::{Disk, Listing};
pub use folder::Folder;
pub use journal::{Sum, sum};
pub use memory::{Memory, Write};
pub use parts::{NoPart, Parts, Why, cut, open_piece};
pub use recover::{Found, Kind, Trouble, look, look_as};
pub use store::Store;
