/// How the light that a camera sees becomes the colours of a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finish {
    /// The last step, from light to colours.
    pub transform: Transform,
    /// How much brighter, in stops: 1 is twice the light.
    pub bright: f64,
    /// How far bright and dark are from each other. 1 is as it is.
    pub contrast: f64,
    /// How bright the light is that contrast leaves as it is.
    pub middle: f64,
    /// Light of this many kelvin becomes white, from 1000 to 15000. More is warmer.
    pub temperature: f64,
    /// Above 0 more magenta, below 0 more green.
    pub tint: f64,
    /// Whether colours that are too strong for any screen are pulled in.
    pub compress: bool,
    /// Whether there are stripes where all is white and nothing can be seen any more. Only for
    /// whoever makes the picture.
    pub stripes: bool,
}

/// The ways from light to colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
    /// As it is. What is too bright or too strong for the screen is cut off.
    Plain,
    /// The one of ACES 2.0 for an sRGB screen.
    Aces2,
    /// Softer, and strong light turns white.
    Agx,
}

impl Default for Finish {
    fn default() -> Self {
        Self {
            transform: Transform::Plain,
            bright: 0.0,
            contrast: 1.0,
            middle: 0.18,
            temperature: 6500.0,
            tint: 0.0,
            compress: false,
            stripes: false,
        }
    }
}
