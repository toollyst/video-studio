//! What the values of a material are called, and what they are when nobody said.
//!
//! These are the names, units and usual values of OpenPBR Surface 1.1. One thing is different:
//! a material that does not say its `base_color` is grey, 0.5, and not 0.8.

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
use Sort::{Color, Direction, Factor, Number, Switch};

/// The name, the sort, the unit in files, and the usual value.
#[rustfmt::skip]
pub const OPENPBR: [(&str, Sort, &str, &[f64]); 41] = [
    ("base_weight", Number, "", &[1.0]),
    ("base_color", Color, "", &[0.8, 0.8, 0.8]),
    ("base_diffuse_roughness", Number, "", &[0.0]),
    ("base_metalness", Number, "", &[0.0]),
    ("specular_weight", Number, "", &[1.0]),
    ("specular_color", Color, "", &[1.0, 1.0, 1.0]),
    ("specular_roughness", Number, "", &[0.3]),
    ("specular_roughness_anisotropy", Number, "", &[0.0]),
    ("specular_ior", Number, "", &[1.5]),
    ("transmission_weight", Number, "", &[0.0]),
    ("transmission_color", Color, "", &[1.0, 1.0, 1.0]),
    ("transmission_depth", Number, "cm", &[0.0]),
    ("transmission_scatter", Color, "", &[0.0, 0.0, 0.0]),
    ("transmission_scatter_anisotropy", Number, "", &[0.0]),
    ("transmission_dispersion_scale", Number, "", &[0.0]),
    ("transmission_dispersion_abbe_number", Number, "", &[20.0]),
    ("subsurface_weight", Number, "", &[0.0]),
    ("subsurface_color", Color, "", &[0.8, 0.8, 0.8]),
    ("subsurface_radius", Number, "cm", &[1.0]),
    ("subsurface_radius_scale", Factor, "", &[1.0, 0.5, 0.25]),
    ("subsurface_scatter_anisotropy", Number, "", &[0.0]),
    ("coat_weight", Number, "", &[0.0]),
    ("coat_color", Color, "", &[1.0, 1.0, 1.0]),
    ("coat_roughness", Number, "", &[0.0]),
    ("coat_roughness_anisotropy", Number, "", &[0.0]),
    ("coat_ior", Number, "", &[1.6]),
    ("coat_darkening", Number, "", &[1.0]),
    ("fuzz_weight", Number, "", &[0.0]),
    ("fuzz_color", Color, "", &[1.0, 1.0, 1.0]),
    ("fuzz_roughness", Number, "", &[0.5]),
    ("emission_luminance", Number, "cd/m2", &[0.0]),
    ("emission_color", Color, "", &[1.0, 1.0, 1.0]),
    ("thin_film_weight", Number, "", &[0.0]),
    ("thin_film_thickness", Number, "um", &[0.5]),
    ("thin_film_ior", Number, "", &[1.4]),
    ("geometry_opacity", Number, "", &[1.0]),
    ("geometry_thin_walled", Switch, "", &[0.0]),
    ("geometry_normal", Direction, "", &[]),
    ("geometry_tangent", Direction, "", &[]),
    ("geometry_coat_normal", Direction, "", &[]),
    ("geometry_coat_tangent", Direction, "", &[]),
];
