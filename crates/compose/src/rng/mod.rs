//! Seeded random numbers that stay stable across releases and platforms.

mod config;
mod splitmix;

pub use splitmix::Rng;

#[cfg(test)]
mod tests;
