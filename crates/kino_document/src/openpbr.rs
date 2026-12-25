//! What the values of a material are called, and what they are when nobody said.
//!
//! These are the names, units, usual values and ranges of OpenPBR Surface 1.1. One thing is
//! different: a material that does not say its `base_color` is grey, 0.5, and not 0.8.

use kino_math::color::on_screen;

use crate::field::{Field, Plain};
use crate::json::{Is, Json};
use crate::value::Color;

/// What sort of value it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// A number.
    Number,
    /// A color.
    Color,
    /// Three factors for red, green and blue. No color space changes them.
    Factor,
    /// Yes or no, 1 or 0.
    Switch,
    /// A direction. The usual one is that of the surface, so it has no numbers here.
    Direction,
}
use Sort::{Direction, Factor, Number, Switch};

/// One value that a material can have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Property {
    /// What it is called.
    pub name: &'static str,
    /// What sort of value it is.
    pub sort: Sort,
    /// The unit in files.
    pub unit: &'static str,
    /// What it is when nobody said, each number for itself. A color is light in ACEScg.
    pub usual: &'static [f64],
    /// The least that a number of it can be.
    pub least: f64,
    /// The most, where there is an end.
    pub most: Option<f64>,
    /// Whether pictures show it yet. Everything else is kept and does nothing.
    pub drawn: bool,
}

impl Property {
    /// The one with this name.
    #[must_use]
    pub fn named(name: &str) -> Option<&'static Self> {
        OPENPBR.iter().find(|one| one.name == name)
    }

    /// Whether it can come from a picture.
    #[must_use]
    pub fn takes_picture(&self) -> bool {
        self.drawn || self.name == "geometry_normal"
    }

    /// The numbers of a fixed value, also when they are out of the range: those of a color as
    /// its space has them, and one number three times. `None` when it is another sort of value.
    #[must_use]
    pub fn read(&self, json: &Json) -> Option<[f64; 3]> {
        Some(match self.sort {
            Number => [f64::of(&json.is)?; 3],
            Switch => [f64::of(&json.is).filter(|x| x.fract() == 0.0)?; 3],
            Sort::Color => Color::of(json)?.v,
            Factor | Direction => Plain::of(&json.is)?,
        })
    }

    /// What it is when nobody says anything, as a file would have it. The usual colors are all
    /// grey, so the numbers of the screen are easy to say.
    #[must_use]
    pub fn usually(&self) -> Json {
        match (self.sort, self.usual) {
            (Direction, _) | (_, []) => Is::Nothing.into(),
            (Number | Switch, [x, ..]) => x.write(),
            (Factor, all) => all.to_vec().write(),
            (Sort::Color, all) => {
                let shown = |x: &f64| (on_screen(*x) * 1e6).round() / 1e6;
                let v: Vec<f64> = all.iter().map(shown).collect();
                let space = Json::from(Is::Text("srgb".into()));
                Is::Object(vec![("space".into(), space), ("v".into(), v.write())]).into()
            }
        }
    }

    /// The number itself, or the end of the range that it is beyond.
    #[must_use]
    pub fn within(&self, x: f64) -> f64 {
        x.max(self.least).min(self.most.unwrap_or(f64::MAX))
    }
}

const fn is(
    name: &'static str,
    sort: Sort,
    unit: &'static str,
    usual: &'static [f64],
    (least, most): (f64, Option<f64>),
    drawn: bool,
) -> Property {
    Property {
        name,
        sort,
        unit,
        usual,
        least,
        most,
        drawn,
    }
}

const UP_TO_1: (f64, Option<f64>) = (0.0, Some(1.0));
const BOTH_WAYS: (f64, Option<f64>) = (-1.0, Some(1.0));
const ENDLESS: (f64, Option<f64>) = (0.0, None);

/// All of them, in the order of the specification.
#[rustfmt::skip]
pub static OPENPBR: [Property; 41] = [
    is("base_weight", Number, "", &[1.0], UP_TO_1, true),
    is("base_color", Sort::Color, "", &[0.5, 0.5, 0.5], UP_TO_1, true),
    is("base_diffuse_roughness", Number, "", &[0.0], UP_TO_1, true),
    is("base_metalness", Number, "", &[0.0], UP_TO_1, true),
    is("specular_weight", Number, "", &[1.0], ENDLESS, true),
    is("specular_color", Sort::Color, "", &[1.0, 1.0, 1.0], UP_TO_1, false),
    is("specular_roughness", Number, "", &[0.3], UP_TO_1, true),
    is("specular_roughness_anisotropy", Number, "", &[0.0], UP_TO_1, false),
    is("specular_ior", Number, "", &[1.5], ENDLESS, true),
    is("transmission_weight", Number, "", &[0.0], UP_TO_1, false),
    is("transmission_color", Sort::Color, "", &[1.0, 1.0, 1.0], UP_TO_1, false),
    is("transmission_depth", Number, "cm", &[0.0], ENDLESS, false),
    is("transmission_scatter", Sort::Color, "", &[0.0, 0.0, 0.0], UP_TO_1, false),
    is("transmission_scatter_anisotropy", Number, "", &[0.0], BOTH_WAYS, false),
    is("transmission_dispersion_scale", Number, "", &[0.0], UP_TO_1, false),
    is("transmission_dispersion_abbe_number", Number, "", &[20.0], ENDLESS, false),
    is("subsurface_weight", Number, "", &[0.0], UP_TO_1, false),
    is("subsurface_color", Sort::Color, "", &[0.8, 0.8, 0.8], UP_TO_1, false),
    is("subsurface_radius", Number, "cm", &[1.0], ENDLESS, false),
    is("subsurface_radius_scale", Factor, "", &[1.0, 0.5, 0.25], UP_TO_1, false),
    is("subsurface_scatter_anisotropy", Number, "", &[0.0], BOTH_WAYS, false),
    is("coat_weight", Number, "", &[0.0], UP_TO_1, true),
    is("coat_color", Sort::Color, "", &[1.0, 1.0, 1.0], UP_TO_1, false),
    is("coat_roughness", Number, "", &[0.0], UP_TO_1, true),
    is("coat_roughness_anisotropy", Number, "", &[0.0], UP_TO_1, false),
    is("coat_ior", Number, "", &[1.6], ENDLESS, true),
    is("coat_darkening", Number, "", &[1.0], UP_TO_1, true),
    is("fuzz_weight", Number, "", &[0.0], UP_TO_1, false),
    is("fuzz_color", Sort::Color, "", &[1.0, 1.0, 1.0], UP_TO_1, false),
    is("fuzz_roughness", Number, "", &[0.5], UP_TO_1, false),
    is("emission_luminance", Number, "cd/m2", &[0.0], ENDLESS, true),
    is("emission_color", Sort::Color, "", &[1.0, 1.0, 1.0], ENDLESS, true),
    is("thin_film_weight", Number, "", &[0.0], UP_TO_1, false),
    is("thin_film_thickness", Number, "um", &[0.5], ENDLESS, false),
    is("thin_film_ior", Number, "", &[1.4], ENDLESS, false),
    is("geometry_opacity", Number, "", &[1.0], UP_TO_1, false),
    is("geometry_thin_walled", Switch, "", &[0.0], UP_TO_1, false),
    is("geometry_normal", Direction, "", &[], BOTH_WAYS, false),
    is("geometry_tangent", Direction, "", &[], BOTH_WAYS, false),
    is("geometry_coat_normal", Direction, "", &[], BOTH_WAYS, false),
    is("geometry_coat_tangent", Direction, "", &[], BOTH_WAYS, false),
];
