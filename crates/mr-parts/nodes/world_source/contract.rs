//! Makes a world inside a pipeline: its cells and how it looks, each part an output of the edge type
//! a reader of that part of a world takes. The cells are given as the readers ask over their edge:
//! all of them where none says what it wants, else those of the boxes wanted. A node of the type
//! keeps nothing of who asks or of what it gave: readers begun over are given it all again.
use std::sync::{Arc, OnceLock};

use crate::edges::the_world::{
    self,
    lighting::{lights::{self, Light, day::{self, Day}}, sky},
    materials,
    parted::Standing,
    volume, world_state,
};
use crate::{NewFeed, World};
use mr_core::{Element, KnobDecl, Knobs, MetaField, Node, OwnFacts, Port};

mr_core::node_type! {
    WorldSource: "Makes a world, given as changes from an empty one: `cells`, those `asked` names, with nothing bound there all of them, `told` saying which boxes were given; `colours` of its materials, its `sky` and its `lights`.";
    takes {}
    roles { asked: world_state::Value }
    gives { cells: volume::Value }
    roles { told: world_state::Value, colours: materials::Value, sky: sky::Lights, lights: lights::Value }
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

/// A world made of its settings, shown at a day.
pub struct Made {
    world: World,
    /// Its settings' values, in their order.
    values: Vec<f64>,
    day: Day,
    /// Its cells, once asked for.
    cells: OnceLock<Standing>,
}

impl Made {
    /// The first value of its member at `path`.
    fn first(&self, path: &str) -> Vec<u32> {
        let new: NewFeed = (self.world.feed)(path).unwrap_or_else(|| panic!("a world stating no `{path}`"));
        new(&self.values)()
    }

    fn standing(&self) -> &Standing {
        self.cells.get_or_init(|| Standing::of(self.first("volume")))
    }
}

#[mr_macros::functions]
impl Made {
    /// The cells asked for.
    #[function(gives = Out::cells)]
    fn cells(&self, asked: Option<&world_state::Value>) -> volume::Value {
        elements(&self.standing().cells(asked))
    }

    /// What is given with those cells.
    #[function(gives = Out::told)]
    fn told(&self, asked: Option<&world_state::Value>) -> world_state::Value {
        self.standing().told(asked)
    }

    /// The colours of its materials.
    #[function(gives = Out::colours)]
    fn colours(&self) -> materials::Value {
        elements(&self.first("materials.colours"))
    }

    /// Its sky.
    #[function(gives = Out::sky)]
    fn sky(&self) -> sky::Lights {
        sky::Lights::of(&self.first("lighting.sky"))
    }

    /// Its lights, the sun where its day has it.
    #[function(gives = Out::lights)]
    fn lights(&self) -> lights::Value {
        let mut words = self.first("lighting.lights");
        let Day { hour, latitude, day } = self.day;
        day::follow(&mut words[..Light::WORDS], 0, &[("hour", hour), ("latitude", latitude), ("day", day)]);
        elements(&words)
    }
}

/// The node making `world`: the settings of it named in `own` and the day are its knobs, every
/// other setting stays at its default.
pub(super) fn made(world: World, own: &'static [&'static str]) -> Node {
    let stated = |k: &&KnobDecl| own.contains(&k.name);
    let knobs = world.settings.iter().filter(stated).copied().chain(day::knobs(day::SHOWN)).collect();
    let looks = [
        the_world::port(Out::colours).gives("materials.colours"),
        the_world::port(Out::sky).gives("lighting.sky"),
        the_world::port(Out::lights).gives("lighting.lights"),
    ];
    Made::node("scalar", Node {
        inputs: hearing(),
        outputs: answering().into_iter().chain(looks).collect(),
        own: of_nothing(&["told", "colours", "sky", "lights"]),
        knobs,
        ..Node::new(mr_core::instance_maker(move |k: &Knobs| {
            let values = world.settings.iter().zip(world.defaults());
            let values = values.map(|(s, default)| if own.contains(&s.name) { k.get(s.name) } else { default }).collect();
            Box::new(Made { world: world.clone(), values, day: Day::of(k), cells: OnceLock::new() })
        }))
    })
}
