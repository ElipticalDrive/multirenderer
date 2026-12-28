//! Makes a world inside a pipeline: its cells and how it looks, each part an output of the edge type
//! a reader of that part of a world takes. The cells are given as the readers ask over their edge:
//! all of them where none says what it wants, else those of the boxes wanted, first all that is so
//! and then what became otherwise. A node of the type keeps what its readers hold: a wish is answered
//! by what differs, and readers begun over are given all of it again. Where a world goes on, it does
//! so by the clock, a value whenever one is due.
use std::sync::{Arc, Mutex};

use crate::edges::the_world::{
    self,
    lighting::{lights, sky},
    materials::{self, media, pictures, transmission},
    meshes::{self, pieces::Lying},
    parted::{Begins, Living},
    volume, world_state,
};
use crate::{NewFeed, World, setting};
use mr_core::{Anew, Element, KnobDecl, Knobs, MetaField, Node, OwnFacts, Port, Timer, Value};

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

/// When a world goes on by a value: the seconds from one to the next, and after how many it stands.
pub const EVERY: KnobDecl = setting::share("every", 0.0, (0.0, 10.0), "seconds from one of its values to the next (0: it stands as it was made)");
pub const TIMES: KnobDecl = setting::count("times", 0.0, (0.0, 1000.0), "how many values it goes on by, and then stands (0: it goes on for ever)");

/// A world made of its settings.
pub struct Made {
    world: World,
    /// Its settings' values, in their order.
    values: Vec<f64>,
    /// Each with how far it has gone on: both are called where the one timer is due.
    cells: (Living, Pace),
    meshes: (Living<Lying>, Pace),
}

/// How what a world gives goes on.
#[derive(Clone)]
struct Pace {
    /// The seconds from one value to the next; none: it stands.
    every: Option<f64>,
    /// The number of its last value; none: it has none.
    last: Option<u32>,
    /// The value it is at, from 1.
    at: u32,
}

impl Pace {
    fn of(every: f64, times: f64) -> Pace {
        Pace { every: (every > 0.0).then_some(every), last: (times >= 1.0).then(|| (times as u32).saturating_add(1)), at: 1 }
    }

    /// The value it is at in this call, the next one asked of `timer`.
    fn now(&mut self, timer: &Timer) -> u32 {
        self.at = self.at.saturating_add(u32::from(timer.came()));
        match self.every.filter(|_| self.last != Some(self.at)) {
            Some(every) => timer.every(every),
            None => timer.never(),
        }
        self.at
    }
}

impl Made {
    fn new(world: World, values: Vec<f64>, pace: Pace) -> Made {
        let begins = |path: &str| -> Begins {
            let (new, values) = ((world.feed)(path), values.clone());
            Box::new(move || new.map_or_else(|| Box::new(Vec::new) as crate::Feed, |new| new(&values)))
        };
        let cells = (Living::of(begins("volume"), volume::port), pace.clone());
        let meshes = (Living::of(begins("meshes"), meshes::port), pace);
        Made { world, values, cells, meshes }
    }

    /// The value of its member at `path`, of the type of `port`, as that type reads it: empty where it
    /// states none.
    fn member<V: Clone + 'static>(&self, path: &str, port: fn(mr_core::PortRole) -> Port) -> V {
        read(&(self.world.feed)(path).map_or(vec![], |new: NewFeed| new(&self.values)()), port)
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
    /// What changed of the cells asked for, all of them first; to readers begun over all they held.
    #[function(gives = Out::cells)]
    fn cells(&mut self, asked: Option<&world_state::Value>, timer: &Timer, anew: &Anew) -> volume::Value {
        let (cells, pace) = &mut self.cells;
        let words = if anew.is() { cells.all() } else { cells.give(asked, pace.now(timer)) };
        elements(&words)
    }

    /// Which boxes they hold with that.
    #[function(gives = Out::told)]
    fn told(&self) -> world_state::Value {
        self.cells.0.told()
    }

    /// As the cells, the pieces of its meshes asked for.
    #[function(gives = Out::meshes)]
    fn meshes(&mut self, asked_of_meshes: Option<&world_state::Value>, timer: &Timer, anew: &Anew) -> meshes::Value {
        let (meshes, pace) = &mut self.meshes;
        let words = if anew.is() { meshes.all() } else { meshes.give(asked_of_meshes, pace.now(timer)) };
        read(&words, meshes::port)
    }

    /// Which boxes they hold with those.
    #[function(gives = Out::told_of_meshes)]
    fn told_of_meshes(&self) -> world_state::Value {
        self.meshes.0.told()
    }

    /// The colours of its materials.
    #[function(gives = Out::colours, afresh)]
    fn colours(&self) -> materials::Value {
        self.member("materials.colours", materials::port)
    }

    /// Their pictures.
    #[function(gives = Out::pictures, afresh)]
    fn pictures(&self) -> pictures::Value {
        self.member("materials.pictures", pictures::port)
    }

    /// The light they let through.
    #[function(gives = Out::transmission, afresh)]
    fn transmission(&self) -> transmission::Value {
        self.member("materials.transmission", transmission::port)
    }

    /// The media around the cells and inside them.
    #[function(gives = Out::media, afresh)]
    fn media(&self) -> media::Value {
        self.member("materials.media", media::port)
    }

    /// Its sky.
    #[function(gives = Out::sky, afresh)]
    fn sky(&self) -> sky::Lights {
        self.member("lighting.sky", sky::port)
    }

    /// Its lights, the sun first, where the day has it at noon.
    #[function(gives = Out::lights, afresh)]
    fn lights(&self) -> lights::Value {
        self.member("lighting.lights", lights::port)
    }
}

/// The node making `world`, which goes on value by value.
impl From<World> for Node {
    fn from(world: World) -> Node {
        made(world, true)
    }
}

/// The node making `world`, its settings its knobs, and with them, where it `goes_on`, when
/// ([`EVERY`], [`TIMES`]). The features its value uses at them are those a view asks for.
pub fn made(world: World, goes_on: bool) -> Node {
    let pace: &[KnobDecl] = if goes_on { &[EVERY, TIMES] } else { &[] };
    let parts = [
        the_world::port(Out::colours).gives("materials.colours"),
        the_world::port(Out::pictures).gives("materials.pictures"),
        the_world::port(Out::transmission).gives("materials.transmission"),
        the_world::port(Out::media).gives("materials.media"),
        the_world::port(Out::sky).gives("lighting.sky"),
        the_world::port(Out::lights).gives("lighting.lights"),
    ];
    let of_meshes = [the_world::port(Out::meshes).gives("meshes"), world_state::port(Out::told_of_meshes).says("meshes")];
    let values = |k: &Knobs, world: &World| -> Vec<f64> { world.settings.iter().map(|s| k.get(s.name)).collect() };
    let used = world.clone();
    // Asked several times as a pipeline is compiled, and what it says costs making the values: those
    // of the settings it was asked at last are kept.
    let last: Mutex<Option<(Vec<f64>, Vec<&'static str>)>> = Mutex::default();
    Made::node("scalar", Node {
        inputs: hearing().into_iter().chain([world_state::port(In::asked_of_meshes).hears("meshes")]).collect(),
        outputs: answering().into_iter().chain(of_meshes).chain(parts).collect(),
        own: of_nothing(&["told", "meshes", "told_of_meshes", "colours", "pictures", "transmission", "media", "sky", "lights"]),
        knobs: world.settings.iter().chain(pace).copied().collect(),
        uses: Some(Arc::new(move |k: &Knobs| {
            let values = values(k, &used);
            let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
            let (_, features) = last.take_if(|l| l.0 == values).unwrap_or_else(|| {
                let features = used.features_at(&values).into_iter().collect();
                (values.clone(), features)
            });
            last.insert((values, features)).1.clone()
        })),
        ..Node::new(mr_core::instance_maker(move |k: &Knobs| {
            let pace = if goes_on { Pace::of(k.get(EVERY.name), k.get(TIMES.name)) } else { Pace::of(0.0, 0.0) };
            Box::new(Made::new(world.clone(), values(k, &world), pace))
        }))
    })
}
