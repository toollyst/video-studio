/// A picture on its way into a film.
#[non_exhaustive]
pub enum Source<'a> {
    /// Rows from the top, with red, green, blue and opacity in one byte each, as a screen gets
    /// them. The opacity is not looked at.
    Memory {
        /// How many points a row has.
        width: u32,
        /// How many rows there are.
        height: u32,
        /// Four bytes for every point.
        rgba: &'a [u8],
    },
    // A picture that is still on the graphics card comes here, for encoders that are there too.
}

/// One picture, encoded.
pub struct Piece {
    /// Which picture of the film it is. The first one is 0.
    pub number: u64,
    /// Whether it can be decoded without the ones before it.
    pub key: bool,
    /// What the encoder made of it.
    pub data: Vec<u8>,
}

/// Turns pictures into the pieces of a film. It may keep a few pictures back, never all of them.
pub trait Encoder {
    /// Begins a film. A `rate` of `(24000, 1001)` is 24000 pictures in 1001 seconds.
    ///
    /// # Errors
    /// When it cannot make films of this size or rate.
    fn start(&mut self, width: u32, height: u32, rate: (u32, u32)) -> Result<(), String>;

    /// The next picture, and its number: 0, 1, 2 and so on. Gives the pieces that are ready.
    ///
    /// # Errors
    /// When it is another number or size, or it cannot be encoded.
    fn push(&mut self, picture: Source<'_>, number: u64) -> Result<Vec<Piece>, String>;

    /// Ends the film and gives the pieces that were kept back. [`Encoder::start`] begins another.
    ///
    /// # Errors
    /// When there is no film, or it cannot be encoded.
    fn finish(&mut self) -> Result<Vec<Piece>, String>;

    /// What a player has to know before the first piece: for AV1 the inside of `av1C`. It is
    /// complete once a piece has come out.
    fn description(&self) -> Vec<u8>;
}
