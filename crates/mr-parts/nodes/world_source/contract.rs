//! Makes a world inside a pipeline: its cells and how it looks, each part an output of the edge type
//! a reader of that part of a world takes. The cells are given as the readers ask over their edge:
//! all of them where none says what it wants, else those of the boxes wanted. A node of the type
//! keeps nothing of who asks or of what it gave: readers begun over are given it all again.
use std::sync::{Arc, Mutex, OnceLock};

use crate::edges::the_world::{
    self,
    lighting::{lights, sky},
    materials::{self, media, pictures, transmission},
    meshes::{self, pieces::Lying},
    parted::{Piece, Standing},
    volume, world_state,
};
use crate::{NewFeed, World};
use mr_core::{Element, KnobDecl, Knobs, MetaField, Node, OwnFacts, Port, Value};

mr_core::node_type! {
    WorldSource: "Makes a world, given as changes from an empty one: `cells` and `meshes`, those `asked` and `asked_of_meshes` name, with nothing bound there all of them, `told` and `told_of_meshes` saying which boxes were given; what its materials are (`colours`, `pictures`, `transmission`, `media`), its `sky` and its `lights`.";
    takes {}
    roles { asked: world_state::Value, asked_of_meshes: world_state::Value }
    gives { cells: volume::Value }
    roles { told: world_state::Value, meshes: meshes::Value, told_of_meshes: world_state::Value, colours: materials::Value, pictures: pictures::Value, transmission: transmission::Value, media: media::Value, sky: sky::Lights, lights: lights::Value }
    of { cells: [] }
    fields: &[MetaField::IS_SOURCE],
}

/// The elements `words` are, in their stored form.
pub(super) fn elements<E: Element>(words: &[u32]) -> Arc<Vec<E>> {
    Arc::new(words.chunks_exact(E::WORDS).map(E::read).collect())
}

/// The input its readers' wishes are heard at, and the outputs every node of the type has that
/// gives cells as they ask.
pub(super) fn hearing() -> Vec<Port> {
    vec![world_state::port(In::asked).hears("cells")]
}
pub(super) fn answering() -> Vec<Port> {
    vec![the_world::port(Out::cells).gives("volume"), world_state::port(Out::told).says("cells")]
}

/// Of `outputs`, those a node of the type has of its own, the data comes from no input: a wish is
/// none.
pub(super) fn of_nothing(outputs: &[&'static str]) -> OwnFacts {
    OwnFacts { of: outputs.iter().map(|o| (*o, vec![])).collect(), ..OwnFacts::default() }
}

/// A world made of its settings.
pub struct Made {
    world: World,
    /// Its settings' values, in their order.
    values: Vec<f64>,
    /// Its cells, and the pieces of its meshes, once asked for.
    cells: OnceLock<Standing>,
    meshes: OnceLock<Standing<Lying>>,
}

impl Made {
    /// The first value of its member at `path`, empty where it states none.
    fn first(&self, path: &str) -> Vec<u32> {
        (self.world.feed)(path).map_or(vec![], |new: NewFeed| new(&self.values)())
    }

    /// The part of it that lies in space at `path`, kept in `kept`.
    fn standing<'a, P: Piece>(&self, kept: &'a OnceLock<Standing<P>>, path: &str) -> &'a Standing<P> {
        kept.get_or_init(|| Standing::of(self.first(path)))
    }

    /// The first value of its member at `path`, of the type of `port`, as that type reads it.
    fn member<V: Clone + 'static>(&self, path: &str, port: fn(mr_core::PortRole) -> Port) -> V {
        read(&self.first(path), port)
    }
}

/// The value of the type of `port` that `words` are.
fn read<V: Clone + 'static>(words: &[u32], port: fn(mr_core::PortRole) -> Port) -> V {
    let stored = port(mr_core::PortRole::UNNAMED).stored.expect("a stored type");
    let value: Value = (stored.download)(words, None, stored.held);
    value.downcast_ref::<V>().expect("a value of its type").clone()
}

#[mr_macros::functions]
impl Made {
    /// The cells asked for.
    #[function(gives = Out::cells)]
    fn cells(&self, asked: Option<&world_state::Value>) -> volume::Value {
        elements(&self.standing(&self.cells, "volume").cells(asked))
    }

    /// What is given with those cells.
    #[function(gives = Out::told)]
    fn told(&self, asked: Option<&world_state::Value>) -> world_state::Value {
        self.standing(&self.cells, "volume").told(asked)
    }

    /// The pieces of its meshes asked for.
    #[function(gives = Out::meshes)]
    fn meshes(&self, asked_of_meshes: Option<&world_state::Value>) -> meshes::Value {
        read(&self.standing(&self.meshes, "meshes").cells(asked_of_meshes), meshes::port)
    }

    /// What is given with those.
    #[function(gives = Out::told_of_meshes)]
    fn told_of_meshes(&self, asked_of_meshes: Option<&world_state::Value>) -> world_state::Value {
        self.standing(&self.meshes, "meshes").told(asked_of_meshes)
    }

    /// The colours of its materials.
    #[function(gives = Out::colours)]
    fn colours(&self) -> materials::Value {
        self.member("materials.colours", materials::port)
    }

    /// Their pictures.
    #[function(gives = Out::pictures)]
    fn pictures(&self) -> pictures::Value {
        self.member("materials.pictures", pictures::port)
    }

    /// The light they let through.
    #[function(gives = Out::transmission)]
    fn transmission(&self) -> transmission::Value {
        self.member("materials.transmission", transmission::port)
    }

    /// The media around the cells and inside them.
    #[function(gives = Out::media)]
    fn media(&self) -> media::Value {
        self.member("materials.media", media::port)
    }

    /// Its sky.
    #[function(gives = Out::sky)]
    fn sky(&self) -> sky::Lights {
        self.member("lighting.sky", sky::port)
    }

    /// Its lights, the sun first, where the day has it at noon.
    #[function(gives = Out::lights)]
    fn lights(&self) -> lights::Value {
        self.member("lighting.lights", lights::port)
    }
}

/// The node making `world`: the settings of it named in `own` are its knobs, every other setting
/// stays at its default. The features its value uses at them are those a view asks for.
pub fn made(world: World, own: &'static [&'static str]) -> Node {
    let stated = |k: &&KnobDecl| own.contains(&k.name);
    let parts = [
        the_world::port(Out::colours).gives("materials.colours"),
        the_world::port(Out::pictures).gives("materials.pictures"),
        the_world::port(Out::transmission).gives("materials.transmission"),
        the_world::port(Out::media).gives("materials.media"),
        the_world::port(Out::sky).gives("lighting.sky"),
        the_world::port(Out::lights).gives("lighting.lights"),
    ];
    let of_meshes = [the_world::port(Out::meshes).gives("meshes"), world_state::port(Out::told_of_meshes).says("meshes")];
    let values = {
        let world = world.clone();
        move |k: &Knobs| -> Vec<f64> {
            let all = world.settings.iter().zip(world.defaults());
            all.map(|(s, default)| if own.contains(&s.name) { k.get(s.name) } else { default }).collect()
        }
    };
    let (at, used) = (values.clone(), world.clone());
    // Asked several times as a pipeline is compiled, and what it says costs making the values: those
    // of the settings it was asked at last are kept.
    let last: Mutex<Option<(Vec<f64>, Vec<&'static str>)>> = Mutex::default();
    Made::node("scalar", Node {
        inputs: hearing().into_iter().chain([world_state::port(In::asked_of_meshes).hears("meshes")]).collect(),
        outputs: answering().into_iter().chain(of_meshes).chain(parts).collect(),
        own: of_nothing(&["told", "meshes", "told_of_meshes", "colours", "pictures", "transmission", "media", "sky", "lights"]),
        knobs: world.settings.iter().filter(stated).copied().collect(),
        uses: Some(Arc::new(move |k: &Knobs| {
            let values = at(k);
            let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
            let (_, features) = last.take_if(|l| l.0 == values).unwrap_or_else(|| {
                let features = used.features_at(&values).into_iter().collect();
                (values.clone(), features)
            });
            last.insert((values, features)).1.clone()
        })),
        ..Node::new(mr_core::instance_maker(move |k: &Knobs| {
            Box::new(Made { world: world.clone(), values: values(k), cells: OnceLock::new(), meshes: OnceLock::new() })
        }))
    })
}
