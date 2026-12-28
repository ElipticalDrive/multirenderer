//! The features a view can request, and the kinds of information they concern. A node supporting one
//! inside itself says so by its ports ([`by_view`]): an input existing only with a feature is an
//! `Option` of its function, given with it; whether it is made with any other its node instance is
//! told as it is made ([`mr_core::Knobs::with`]).
use mr_core::{Feature, TypePart};

use crate::image::COLOUR;

/// How much of a light is seen from a point: the kind of information a light's share carries
/// (`edges::light_share`), apart from the colour made of it.
pub(crate) const LIGHT_SEEN: mr_core::InformationKind =
    mr_core::InformationKind { name: "light seen", doc: "how much of a light is seen from a point, what lies between taken away" };

/// How much of the sky is seen from a surface: the kind of information how open the sky is there
/// carries (`edges::sky_openness`), apart from the colour made of it.
pub(crate) const SKY_SEEN: mr_core::InformationKind =
    mr_core::InformationKind { name: "sky seen", doc: "how much of the sky is seen from a surface, what lies near taken away" };

/// The light arriving at a surface from other surfaces: the kind of information what a technique
/// finding it gives carries (`edges::arriving_light`), apart from the colour made of it.
pub(crate) const LIGHT_ARRIVING: mr_core::InformationKind =
    mr_core::InformationKind { name: "light arriving", doc: "the light arriving at a surface from other surfaces, their colours in it" };

/// The colour of a surface itself, whatever light falls on it: the kind of information what gives it
/// carries (`edges::surface_colour`), apart from the colour made of it.
pub(crate) const SURFACE_COLOUR: mr_core::InformationKind =
    mr_core::InformationKind { name: "surface colour", doc: "the colour of a surface itself, whatever light falls on it" };

/// The light arriving at a surface straight from the world's lights: the kind of information what
/// sums it carries (`edges::direct_light`), apart from the colour made of it.
pub(crate) const LIGHT_DIRECT: mr_core::InformationKind =
    mr_core::InformationKind { name: "direct light", doc: "the light arriving at a surface straight from the lights, what lies between taken away" };

/// The light a medium scatters towards the eye: the kind of information what a medium does over a
/// stretch of a ray carries (`edges::medium_stretch`) beside how much of a light is seen from
/// there.
pub(crate) const LIGHT_SCATTERED: mr_core::InformationKind =
    mr_core::InformationKind { name: "light scattered", doc: "the light a medium scatters towards the eye, the lights' colours in it" };

/// Declares the features a view can request ([`crate::edges::camera_data`]): each a constant, and
/// all of them [`VIEWED`], in the order declared, which is the order the view's parts hold them in.
macro_rules! viewed {
    ($($(#[$doc:meta])* $see:vis const $name:ident: Feature = $feature:expr;)*) => {
        $($(#[$doc])* $see const $name: Feature = $feature;)*
        /// The features a view can request, in the order its parts hold them.
        pub(crate) const VIEWED: &[Feature] = &[$($name),*];
    };
}

viewed! {
    /// Lighting: the light falling on a face by its side, and the sky where a ray meets nothing.
    /// Without it a face shows its material's colour as it is and a miss is black; a port reading
    /// lights exists only with it.
    pub const LIGHTING: Feature = Feature {
        name: "lighting",
        doc: "light on each face by the side it faces, the sky on a miss; without it: material colours as they are, a miss black",
        concerns: &[COLOUR],
    };

    /// Extent: a light's size, a direction light's disc, a point's diameter and an area light's
    /// parallelogram alike,
    /// shadow rays cast towards places across it. Without it every light is seen at its centre (one
    /// ray along `lights::toward`, the hard shadow); a port reading lights across their extent
    /// declares it.
    pub const EXTENT: Feature = Feature {
        name: "extent",
        doc: "a light's size (a direction light's disc, a point light's diameter, an area light's parallelogram), shadow rays towards places across it; without it: each light seen at its centre, one ray towards it",
        concerns: &[COLOUR, LIGHT_SEEN, LIGHT_DIRECT, LIGHT_ARRIVING],
    };

    /// Light textures: a light shining through the texture it names of the world's map, spread
    /// over the sphere around it, so by the direction its light leaves in, per colour
    /// (`lights::coordinates`): a spot light is a point light with a texture dark outside its
    /// cone. Without it every light shines alike every way; a port reading the map for the lights
    /// exists only with it.
    pub(crate) const LIGHT_TEXTURES: Feature = Feature {
        name: "light_textures",
        doc: "a light shining through the texture it names, by the direction its light leaves in, per colour (a spot light: a point light with a texture dark outside its cone); without it: every light alike every way",
        concerns: &[COLOUR, LIGHT_DIRECT, LIGHT_ARRIVING, LIGHT_SCATTERED],
    };

    /// Textures: a picture on the faces of a block in place of its material's one flat colour.
    /// Without it every face shows its material's colour; a port reading pictures exists only with
    /// it.
    pub const TEXTURES: Feature = Feature {
        name: "textures",
        doc: "a picture on the faces of blocks, the texel at the place hit in place of the material's flat colour; without it: flat colours",
        concerns: &[COLOUR, SURFACE_COLOUR, LIGHT_ARRIVING],
    };

    /// Fractional coordinates: a face shows its texture at the coordinates its corners state, a
    /// part of the picture where they cover a part, repeated where they pass its edge. Without it
    /// a face shows its texture once, whole (`edges::the_world::materials::pictures`).
    pub(crate) const FRACTIONAL_COORDINATES: Feature = Feature {
        name: "fractional_coordinates",
        doc: "with textures, a face showing its texture at the coordinates its corners state, a part of the picture or the picture repeated; without it: the picture once, whole",
        concerns: &[COLOUR, SURFACE_COLOUR, LIGHT_ARRIVING],
    };

    /// Mip levels: with textures, a texture seen far away or aslant shows the mean of its texels
    /// under the pixel, from the texture's level of means whose texels the pixel covers about one
    /// of; without it (or no levels fed): the nearest texel. A port reading levels exists only with
    /// it and with textures.
    pub const MIP_LEVELS: Feature = Feature {
        name: "mip_levels",
        doc: "with textures, a texture far away or aslant showing the mean of its texels under the pixel (its level of means by the pixel's footprint); without it: the nearest texel",
        concerns: &[COLOUR, SURFACE_COLOUR],
    };

    /// Footprint: a texture read covers the ray's footprint at the hit, its width there as its
    /// camera stated it (the part `footprint` of hits, given by whoever casts the ray); without it
    /// every read is a sample at a point, zero width. A port reading the footprint declares it.
    pub const FOOTPRINT: Feature = Feature {
        name: "footprint",
        doc: "a texture read covering the ray's footprint at the hit (as wide as the ray is there, as its camera states it), which mip levels choose their level by; without it: each read a sample at a point, zero width",
        concerns: &[COLOUR],
    };

    /// Transparency: a material letting through a share of the light, a number of its own that a
    /// texture may refine (`edges::the_world::materials::transmission`); what lies behind is seen
    /// through it, and a light behind shines through it. Without it every surface is opaque.
    pub(crate) const TRANSPARENCY: Feature = Feature {
        name: "transparency",
        doc: "a surface letting through its material's share of light (a number, a texture refining it), what lies behind seen and lit through it; without it: every surface opaque",
        concerns: &[COLOUR, LIGHT_SEEN, LIGHT_DIRECT, SKY_SEEN, LIGHT_ARRIVING],
    };

    /// Media: the world's media ([`crate::edges::the_world::materials::media`]) between the eye and
    /// what it sees, taking light away and scattering it in. Without it the view is seen as if
    /// through empty space.
    pub const MEDIA: Feature = Feature {
        name: "media",
        doc: "the world's media between the eye and what it sees, taking light away and scattering it in; without it: empty space",
        concerns: &[COLOUR],
    };

    /// Media between surfaces: where a view goes on through surfaces, the light of each dimmed by
    /// the media before that surface alone, the shading asking what they do over the stretches
    /// behind the first (`edges::medium_stretch`). Without it the media of the whole ray are
    /// applied to the finished colour, so any shading goes with them.
    pub(crate) const MEDIA_BETWEEN_SURFACES: Feature = Feature {
        name: "media_between_surfaces",
        doc: "with media, the light of each surface seen through others taken away and scattered in by the media before that surface alone; without it: by those of the whole ray, on the finished colour",
        concerns: &[COLOUR],
    };

    /// Bounces: light reaching a surface off what a ray leaving it meets, beside the light it
    /// takes from the lights and the sky's side. A shading takes it from another node, by an input
    /// existing only with it (`edges::arriving_light`).
    pub(crate) const BOUNCES: Feature = Feature {
        name: "bounces",
        doc: "light reaching a surface off other surfaces, by rays leaving it; without it: only the lights' own light and the sky's by side",
        concerns: &[COLOUR],
    };

    /// Occlusion: the sky's light on a surface dimmed by the share of it the surfaces near hide. It
    /// approximates bounced light, so with [`BOUNCES`] asked too the bounces alone are done.
    /// A shading takes that share from another node, by an input existing only with it
    /// (`edges::sky_openness`).
    pub(crate) const OCCLUSION: Feature = Feature {
        name: "occlusion",
        doc: "the sky's light on a surface dimmed by what the surfaces near it hide (with bounces asked too, only those are done); without it: undimmed",
        concerns: &[COLOUR],
    };

    /// Coloured shadows: the share of a light seen from a point followed per colour, so what lets
    /// through one colour more than another colours the light behind it. Without it a share is one
    /// number. It concerns the share alone: a technique giving shares states the part `colour` it
    /// gives, a reader of shares reads that part only with it (`edges::light_share`).
    pub(crate) const COLOURED_SHADOWS: Feature = Feature {
        name: "coloured_shadows",
        doc: "the share of a light seen from a point one number per colour, a coloured pane colouring the light behind it; without it: one number",
        concerns: &[LIGHT_SEEN],
    };

    /// Textures on meshes: each corner of a triangle holds the texture it shows and its
    /// coordinates there, in the picture's own units (the triangles' part `coordinates`), and a
    /// hit on one its place in the texture map (the hits' part `mapped`), a feature of its own
    /// beside [`TEXTURES`]. Without it a triangle holds no coordinates and shows its material as a
    /// block's face does.
    pub const MESH_TEXTURES: Feature = Feature {
        name: "mesh_textures",
        doc: "texture coordinates on the corners of triangles, into the world's one texture map, with textures a mesh showing its texels by them; without it: triangles hold none",
        concerns: &[COLOUR, LIGHT_ARRIVING],
    };
}

/// A feature as a part of a type holding it: of a node's set of features
/// ([`mr_core::ElementPart`]), or of a type stating it ([`mr_core::Parts::stated`](field@mr_core::Parts::stated)).
pub const fn part(f: Feature) -> TypePart {
    TypePart { name: f.name, doc: f.doc, needs: &[] }
}

/// `c` taking its features from its view: each input of a type whose input nodes state
/// features ([`mr_core::Parts::stated`](field@mr_core::Parts::stated), the view's) reads every
/// one of them that a port of `c` declares ([`mr_core::Port::features`]), so `c` is made with
/// those its view holds (`mr_core::features`), none where it holds none. Nothing of its work reads the view for it.
pub(crate) fn by_view(mut c: mr_core::Node) -> mr_core::Node {
    let own: Vec<&'static str> = c.inputs.iter().chain(&c.outputs).flat_map(mr_core::Port::features).map(|f| f.name).collect();
    for input in &mut c.inputs {
        let stated = input.parts.as_ref().map_or(&[][..], |p| p.stated);
        for &name in stated.iter().filter(|n| own.contains(n)) {
            if !input.reads.iter().any(|(r, _)| *r == name) {
                *input = input.clone().reads(name);
            }
        }
    }
    c
}
