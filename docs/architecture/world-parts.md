# What the world holds: lights, media, textures

The parts of the one world edge ([The world](world.md)), and what a structure makes of them.

### G24 Lights

Lighting is one thing (owner, 2026-12-08): the part is what the world stores and gives of its light,
and the feature lighting requested with the view is what makes a node read it, so a world stating no
lighting part supports no lit structure. Lights reach a node only as this part of the world edge:
there is no edge type for lights. The world alone distributes lights, what shines (owner,
2026-12-23, 2026-12-24): a node may stand as a filter that takes the lights and gives a new, pruned
version of them, or the list of the ids of the lights to take into account.

The part holds a list of lights, each stating its colour and its intensity, of four kinds (owner,
2026-12-26):
- *direction*: parallel and uniform, with a softness, its angular size;
- *point*: with a diameter;
- *ambient*: uniform and without direction;
- *area*: shining from a surface.

A sun is a direction light, and sunlight is no concept within the structure. A light may carry a
texture where its kind allows one, as if on a sphere around it: the light leaving in a direction is
changed by the texture's transparency there (owner, 2026-12-26). **◇** That is a feature, by the
rule of [Features](features.md). A spot light is a point light with a texture, no kind of its own
(owner, 2026-12-26).

A light's size (a softness, a diameter, an area) is one feature, extent, stated by the view beside
lighting and read only by the lights input of a shading that casts rays across a light (owner,
2026-12-13). Without it every light that has a size is seen at its centre, one ray along the one
reduction of a light to a point. A view asking it is refused for a structure holding any reader that
sees lights only at their centre.

Bounced light and ambient occlusion are features of the one shading by the world's lights, as a
light's size is, with no shading type of their own; where both are asked, only the bounces are
rendered (owner, 2026-12-23).

The picture always follows the threshold of faint lights, the reference too, with no toggle for
whether it does; the view requests the threshold, a tunable number on a logarithmic knob (owner,
2026-12-23). **◇** Its unit is stops below the view's white. **◇** A light counts at a point where
its strength there reaches the threshold, so leaving out lights that nowhere reach it changes
nothing in the picture.

### G20 Shares: what a point sees of a light

What arrives at a point of a surface is no light of the world but a result a node computes, as hits
and colours are, and may travel on an edge (owner, 2026-12-24). So a shading takes from other nodes
how much of a light is seen from a point (a share, from 0 to 1) and the light arriving there from
other surfaces, so that any shadow technique goes with any bounce technique: N + M techniques, not N
x M.

Coloured shadows are a feature (owner, 2026-12-24): a share is one number, and one per colour where
the feature is requested, so both exist and what is not requested costs nothing. **◇** The feature
concerns the share, not the shading's colour, and a share technique that does not support it is
refused where it is requested, as with any feature.

Ambient occlusion is a share of its own (owner, 2026-12-24): how open the sky is at a point, from 0
to 1, with its own node type and reference. It is no part of the light arriving from other surfaces.

### G21 Media

Media are a job of their own (owner, 2026-12-10): the lighting part also describes the world's
media, as data of the world beside its lights: each a participating medium fully described, what it
takes away of the light per unit of distance and which share of that it scatters (each per colour
channel), the light it gives of its own, its phase's anisotropy, the height over which it halves and
the height that is stated at, and its index of refraction (owner, 2026-12-11: widened to all a
medium may later need), each field with a value meaning nothing; whether the picture shows media is
a feature requested with the view, a knob of the view input as lighting and textures are. So media
combine with any surface technique, and no surface technique has a medium variant of its own.

Where a medium lies is said by the world's cells, by material. **◇** The media are a list by
material: the first is the one around the cells, filling the space no cell fills, and the one at
number m fills the cells of material m; past the end of the list there is none. Two touching cells
that let light through and are of one material have no border: they are one continuous body, whose
inner faces dim, colour and count as nothing. Of different materials they have a border and no
surface: no face of its own dims or colours the light there, but what changes from one medium to the
next acts, so refraction at the border stays possible. Towards empty space each has its surface
(owner, 2026-12-25). **◇** Whether a cell lets light through is said by its material's number, not
by a texture on a face, as such a border has no face. It is decided in one place, for the eye's rays
and those towards a light alike, which tells whoever asks where along the ray the medium changes.

**◇** The media are met along a ray in the order of their distance, each over the stretch of the ray
inside it: the space before the first cell, a body of touching cells of one material as one stretch,
the space behind it.

**◇** Two node types realise them. One gives, asked over any stretch of a ray, what one medium does
to the light there: the share of it kept, and the light added; it takes the media, the sky, the
lights and their shares. The other takes the shaded colour, the camera's rays, the query, the light
the materials let through and the first's answers, walks each ray up to the surface that stops it,
and gives the colour seen through the media, in the form. So a technique for a medium is written
once, whoever walks the ray.

**◇** Media between surfaces are a feature of their own: with it the light of each surface a ray
passes is dimmed by the media before that surface alone, the shading that goes on through surfaces
asking the same node over the stretches behind the first. Without it the media of the whole ray are
applied to the finished colour, so any shading goes with them.

**◇** A technique is of the medium type only where its meaning is what a medium does to the light on
its way to the eye; one that fits only by a special case stays of the type it is of. **◇** The world
describes more than its techniques render: a technique reads only the fields it uses, and a
reference of a technique (or of the medium type) meeting a medium whose field it does not render,
away from its value meaning nothing, refuses that world rather than ignore it. Today the emission,
the anisotropy and the index of refraction are described by the world and rendered by no technique.

**◇** A medium's shapes compose within its one description, the same for every world: its extinction
stated at the height `base`, halving over `halving` of height going up (going down where negative;
even where 0). What a ray meets of a medium, its optical depth over a stretch, is written once with
the description (and once exactly, for references), and every reader of media takes it, so a new
shape is a field of the description and a factor of that depth: never a technique, a reference, a
program or a generator of its own.

The medium type is one meaning, what a medium between the eye and a surface does to the light; the
light it scatters in, the sky's and the lights', are features that may be left out (owner,
2026-12-23). **◇** The sky's light is scattered evenly and unshadowed (in closed form), a light's by
the share of it seen from each part of the ray (a march), taken from another node as a shading takes
it, so any shadow technique reaches a medium.

### F9 Textures

Textures are a feature and one the bench cannot be without: every block must be able to have a
texture, a picture on its faces in place of one flat colour (owner, 2026-12-07). Textures are two
layers (owner, 2026-12-07): one texture map per world, a single picture loaded once from an embedded
file or generated, is a value of the world's materials part; a block type's description holds, per
face, ids into the map and, as a feature, the coordinates of the face's corners in it (owner,
2026-12-08), and a shader reads a texture only through that mapping. A face stating no coordinates
is the unit square over its picture, its corners at 0,0 1,0 1,1 and 0,1. The mapping is the standard
one: each corner of the face has its coordinates, and a point of the face takes the coordinates
interpolated between them, so turning and mirroring need nothing of their own (left 1 and right 0 is
a mirrored picture). Coordinates that are not whole numbers are a feature the view can request;
without it a face's coordinates are rounded to the nearest whole ones that fill a full square, which
need less arithmetic (owner, 2026-12-24). So without it a block's face always shows exactly one full
picture, also where its coordinates run from 0 to 2; repeating a picture belongs to the feature
(owner, 2026-12-24). Mip levels are levels of the map. Whether the map is virtual (only the parts in
use held) is decided by a measurement.

Texture read footprints are a feature (owner, 2026-12-22: "Yes, texture read footprints should be a
feature; The equivalent of 0 being a sample at a point."): a read covers what its footprint covers,
and a footprint of zero width, its value without the feature, is a sample at a point.

**◇** The most samples along a footprint's long axis (anisotropic filtering) is a knob of the view,
1 being one sample; no shader names a filter. The one read of materials holds it, references read
through the same filter, and a test of its own checks the filter against the exact mean over the
footprint.

Textures are data as well as images (owner, 2026-12-08): a texture of the map may describe a
property of a material as well as an image mapped on a block's face. The share of light a material
lets through is a plain number of the material, which a texture may refine, so transparency needs no
textures (owner, 2026-12-23).

**◇** What passes is the number times the texture's share, per colour, so a coloured pane colours
the light; where no texture is mapped it is the number. Touching cells that let light through have
no surface between them ([G21]). A ray towards a light is reduced by what each surface it meets lets
through, as the eye's is; whether the light's share keeps that per colour is the feature of coloured
shadows ([G20]).

Every mesh states coordinates into the same map for each corner of its triangles, never optional
(owner, 2026-12-08). Textures on meshes are a feature of their own (owner, 2026-12-07): the
coordinates are a part of the triangles type held only with that feature; the meshes made from
blocks take them from the block type's face mapping. So a hit, on a block or on a mesh, always has a
place in the texture map. A corner's coordinates are in its texture's own units, beside the number
of the texture; the view asks for the feature, and a node between a query over a mesh and what reads
it gives its hits their place.

Textures requested are met wherever the structure can do them (owner, 2026-12-08): a world stating
no textures does not lack them but counts as one whose every texture is its material's plain colour,
and is rendered with plain colours. Only a structure that cannot do textures makes the request
invalid.
