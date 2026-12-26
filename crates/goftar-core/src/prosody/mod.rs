//! Where a text rests, what is drawn out, and how a sound is made to follow that.

pub mod perform;
pub mod score;
pub mod words;

pub use perform::{phrasing_of, Phrasing};
pub use score::{rest_between, score_of, Manner, Score};
