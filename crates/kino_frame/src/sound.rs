//! What is heard in a film, in plain values: which part of which file, when, and how loud.

/// All that is heard in a film. Every moment and every length is a number of samples.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    /// How many samples there are in a second.
    pub rate: u32,
    /// How long the film is.
    pub length: i64,
    /// Where sounds come together. The first one is what is heard in the end, and every other one
    /// goes into one that stands before it.
    pub buses: Vec<Joined>,
    /// The sounds, always in the same order: numbers that are added in another one give another
    /// sum.
    pub sounds: Vec<Sounding>,
}

/// Where sounds come together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joined {
    /// Which one it goes into.
    pub to: usize,
    /// By how much that is multiplied.
    pub gain: f32,
}

/// A part of a file that is heard.
#[derive(Clone, Debug, PartialEq)]
pub struct Sounding {
    /// Which one it is for whoever made the list. That one also knows where in the scene it is,
    /// because that does not matter before the very end.
    pub number: usize,
    /// The hash of the file.
    pub file: String,
    /// Where in the film it begins. That can be before the film.
    pub start: i64,
    /// Where in the file it begins.
    pub from: i64,
    /// How long it is. Without it to the end of the file.
    pub len: Option<i64>,
    /// By how much it is multiplied at some samples of the file. Between two of these it goes
    /// straight, and before the first and after the last one it stays the same.
    pub gain: Vec<(i64, f32)>,
    /// How long it takes to come and to go.
    pub fades: [i64; 2],
    /// How much of that was over before it begins, and how much comes after its end.
    pub faded: [i64; 2],
    /// How long it takes to begin in the middle, or to end there, without a click.
    pub soft: [i64; 2],
    /// Which bus it goes into.
    pub bus: usize,
}
