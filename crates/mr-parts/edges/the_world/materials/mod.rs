//! The colours of a world's materials, as the world ideally looks: a list of items, the colour
//! of material `k` (1 and up; 0 is empty space, which has none) at index `k` - 1. A material past
//! the end of the list has the list's last colour; an empty list colours nothing (black). Each
//! colour is red, green and blue, 0 to 1 for what a white light shows as white.
pub(crate) mod patterned;
pub mod levels;
pub mod media;
pub mod pictures;
mod seen;
pub(crate) mod seen_through;
pub use seen::{Kept, Seen};
pub(crate) use seen::{
    Features, kept_code, kept_featured, level_texel_wgsl, pictures_port, stated_level_texel_wgsl, seen_code, seen_holdings, seen_ports, seen_reads, seen_wgsl, unread_wgsl,
};
pub(crate) mod sheet;
pub mod transmission;

use mr_core::{ApiType, Category, Difference, Element, Field, Number, Port, Role, Vec3};

use crate::list;

/// The materials as a whole; never a value of its own (its members are).
pub struct Materials;

super::of_members! {
    Materials: "world materials", "The materials' colours, their pictures, the light they let through and the media inside them.";
    "colours": "the colour of each material" = || port(mr_core::PortRole::UNNAMED), |p| crate::feed::leaf(p, feed::<W>);
    "pictures": "the texture map and each block face's texture in it" = || pictures::port(mr_core::PortRole::UNNAMED), |p| crate::feed::leaf(p, W::PICTURES.unwrap_or(patterned::feed::<W>));
    "transmission": "the share of light each material lets through, times its texture's where it maps one, per colour" = || transmission::port(mr_core::PortRole::UNNAMED), |p| crate::feed::leaf(p, transmission::feed::<W>);
    "media": "the medium around the cells, then the one inside those of each material: matter taking light away, scattering it and giving its own" = || media::port(mr_core::PortRole::UNNAMED), |p| crate::feed::leaf(p, media::feed::<W>);
    gives Value, pictures::Value, transmission::Value, media::Value
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub colour: Vec3,
}

/// A world whose materials look the same every value: what [`feed`] needs of it.
pub trait Coloured {
    /// The colour of material 1, 2, ... (a material past the end has the last one).
    const COLOURS: &'static [[f32; 3]];
    /// The colours of the settings' values: [`Coloured::COLOURS`], unless a world's colours
    /// depend on its settings.
    fn colours(_: &[f64]) -> Vec<[f32; 3]> {
        Self::COLOURS.to_vec()
    }
}

/// The colours of a [`Coloured`] world's materials, each value.
pub fn feed<C: Coloured>(values: &[f64]) -> crate::Feed {
    let colours = C::colours(values);
    Box::new(move || {
        let mut out = vec![];
        colours.iter().for_each(|&colour| Material { colour }.write(&mut out));
        out
    })
}

/// What WGSL code sees of a material.
const WGSL: &str = "struct Material { r: f32, g: f32, b: f32 }\n";

impl Element for Material {
    const CATEGORY: Category =
        Category::new("materials", "The colour of one material.");
    const WORDS: usize = 3;
    const TYPES: &'static [ApiType] = &[ApiType { api: "wgsl", name: "Material", decls: WGSL }];
    #[inline]
    fn write(&self, out: &mut Vec<u32>) {
        self.colour.write(out);
    }
    #[inline]
    fn read(w: &[u32]) -> Self {
        Material { colour: Vec3::read(w) }
    }
    /// Per number of the colour, its rounding steps.
    const FIELDS: &'static [Field] = &[
        Field { name: "r", word: 0, number: Number::F32 },
        Field { name: "g", word: 1, number: Number::F32 },
        Field { name: "b", word: 2, number: Number::F32 },
    ];
    const MEASURE: Option<fn(&Self, &Self) -> Vec<Difference>> = Some(|a, b| (Vec3::MEASURE.expect("measured"))(&a.colour, &b.colour));
}

/// What a materials edge carries.
pub type Value = list::Value<Material>;

/// The colour of `material` (not 0) by the list `list`, as the type states it.
pub fn colour(list: &[Material], material: u16) -> Vec3 {
    let k = (material as usize).saturating_sub(1);
    list.get(k).or(list.last()).map_or([0.0; 3], |m| m.colour)
}

/// A port carrying materials; stored, one `Material` per item.
pub fn port(role: impl Role) -> Port {
    super::stated(list::port::<Material>(role), None).category(Category::new(
        "materials",
        "The colour of each of a world's materials.",
    ))
}

/// Textures are shown as a sheet of the materials' faces ([`sheet`]).
pub(crate) fn observer() -> crate::Observer {
    crate::Observer { ty: std::any::TypeId::of::<pictures::Value>(), seen: sheet::seen, code: &[] }
}
