//! The cells of a world kept in a file, which whoever runs the pipeline lends: the changes from an
//! empty world written as the way `runs` writes them ([`volume::Runs`]). How the world looks is no
//! part of the file: another node says it. A file that cannot be read, or holds no such cells,
//! fails the pipeline, naming it.
use crate::edges::the_world::{parted::Living, volume::{self, Runs}, world_state};
use crate::nodes::world_source::{In, Out, answering, elements, hearing, of_nothing};
use mr_core::{Anew, Element, File, FileDecl, Knobs, Node, Timer, Way};

/// The one file read.
const FILE: FileDecl = FileDecl { name: "cells", doc: "the world's cells, as changes from an empty world written by the way `runs`" };

struct NodeInstance {
    cells: Living,
}

/// The cells of `file`, its runs going as `runs` say, in the stored form.
fn read(file: &File, runs: &Knobs) -> Result<Vec<u32>, String> {
    let cells = Runs::read(&file.all()?, runs).map_err(|why| format!("{file:?}: {why}"))?;
    let mut words = vec![];
    cells.iter().for_each(|c| c.write(&mut words));
    match volume::breaches(&cells).iter().position(|&b| b != 0) {
        Some(k) => Err(format!("{file:?}: cell {:?} is set twice", cells[k].cell)),
        None => Ok(words),
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Those of the cells asked for its readers have not; to readers begun over all they held.
    #[function(gives = Out::cells)]
    fn cells(&mut self, asked: Option<&world_state::Value>, timer: &Timer, anew: &Anew) -> volume::Value {
        timer.never();
        elements(&if anew.is() { self.cells.all() } else { self.cells.give(asked, 1) })
    }

    /// Which boxes they hold with that.
    #[function(gives = Out::told)]
    fn told(&self) -> world_state::Value {
        self.cells.told()
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: hearing(),
        outputs: answering(),
        own: of_nothing(&["told"]),
        knobs: Runs::KNOBS.to_vec(),
        files: vec![FILE],
        ..Node::new(mr_core::instance_maker(|k: &Knobs| {
            let runs = Knobs { values: Runs::KNOBS.iter().map(|d| (d.name, k.get(d.name))).collect(), ..Knobs::default() };
            let file = k.file(FILE.name);
            let all = move || read(&file, &runs).unwrap_or_else(|why| panic!("{why}"));
            let begins = move || {
                let all = all();
                Box::new(move || all.clone()) as crate::Feed
            };
            Box::new(NodeInstance { cells: Living::of(Box::new(begins), volume::port) })
        }))
    })
}
