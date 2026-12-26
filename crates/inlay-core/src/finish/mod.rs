//! Finishing a part's slopes and curves with a ball end mill.
//!
//! [`kernel`] says how low a ball can go over a part. Everything here that
//! lays a path asks it, and nothing works out by itself where the part is.

pub mod kernel;

#[cfg(test)]
mod tests;
