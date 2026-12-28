//! The cells of a world kept in a file, which whoever runs the pipeline lends: the changes from an
//! empty world written as the way `runs` writes them ([`volume::Runs`]). How the world looks is no
//! part of the file: another node says it. A file that cannot be read, or holds no such cells,
//! fails the pipeline, naming it.
use std::sync::OnceLock;

use crate::edges::the_world::{parted::Standing, volume::{self, Runs}, world_state};
use crate::nodes::world_source::{In, Out, answering, elements, hearing, of_nothing};
use mr_core::{Element, File, FileDecl, Knobs, Node, Way};

/// The one file read.
const FILE: FileDecl = FileDecl { name: "cells", doc: "the world's cells, as changes from an empty world written by the way `runs`" };

struct NodeInstance {
    file: File,
    /// How the runs of the file go.
    runs: Knobs,
    /// Its cells, once asked for.
    cells: OnceLock<Standing>,
}

impl NodeInstance {
    /// The cells of the file, in the stored form.
    fn read(&self) -> Result<Vec<u32>, String> {
        let cells = Runs::read(&self.file.all()?, &self.runs).map_err(|why| format!("{:?}: {why}", self.file))?;
        let mut words = vec![];
        cells.iter().for_each(|c| c.write(&mut words));
        match volume::breaches(&cells).iter().position(|&b| b != 0) {
            Some(k) => Err(format!("{:?}: cell {:?} is set twice", self.file, cells[k].cell)),
            None => Ok(words),
        }
    }

    fn standing(&self) -> &Standing {
        self.cells.get_or_init(|| Standing::of(self.read().unwrap_or_else(|why| panic!("{why}"))))
    }
}

#[mr_macros::functions]
impl NodeInstance {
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
            Box::new(NodeInstance { file: k.file(FILE.name), runs, cells: OnceLock::new() })
        }))
    })
}
