//! Finishing a part's slopes and curves with a ball end mill.
//!
//! [`kernel`] says how low a ball can go over a part. Everything here that
//! lays a path asks it, and nothing works out by itself where the part is.
//! [`passes`] is what the rest of the app asks: the path over a part.

mod fence;
mod grid;
pub mod into;
pub mod kernel;
pub mod left;
mod levels;
pub mod looked;
mod lines;
mod measure;
mod order;
pub mod passes;
mod path;
pub mod pick;
mod surface;
mod walls;

pub(crate) use path::less;

#[cfg(test)]
pub(crate) mod tests;
