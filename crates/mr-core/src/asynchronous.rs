//! Asynchronous edges: values arriving at times not known in advance, their reader never waiting.
//!
//! An edge marked `async` splits the pipeline into sections joined by the other edges, but for
//! those from an input node: an input node joins no sections by being read, every section reading
//! it holding it and reading the value the caller set (only what requires alignment with it, a
//! group joining it, is one section with it). Its producer is the section joined to its source;
//! that section is a pipeline of its own, a task of the scheduler ([`crate::scheduler`]), which
//! runs it again and again as long as what it needs is there, each run finishing one value of every
//! asynchronous output it has. The rest (the section holding the pipeline's outputs where one
//! does, and any section feeding no asynchronous edge of another section) is the caller's section,
//! run each time the caller asks for its outputs' next values. Every section reading an
//! asynchronous edge of another pipeline, the caller's or a producer alike, holds where the source
//! node instance was a node instance of the system's own with the same id and outputs
//! ([`Arrival`]), whose one function hands on, once a run of that section's pipeline, the value it
//! took when the run started: the oldest the producer finished and the section had not taken, in
//! its stored form, oldest first. Every value has a number beside it, the line's count of its
//! source's values ([`queue::Mark`]), which an input may read ([`crate::Io::read_number`]). In a
//! run in which none had arrived a whole state is the last that did, under the number it had (the
//! empty value of its type before the first), and of a type of changes the empty value: no change
//! twice. What is held was made before a switch the section now awaits is held no more. Gates,
//! being their edge, hand each value on once. An edge whose source the reading pipeline runs itself
//! (the caller's section feeding itself, a producer feeding itself) is a late edge of that
//! pipeline: each value its source finishes reaches the input in the pipeline's next run, the empty
//! value in its first.
//!
//! A node instance is one section's with all its functions, but for those that state themselves
//! apart ([`crate::Node::apart`]): a function reading an input that reads its own node instance's
//! output ([`crate::Port::reads_own`](fn@crate::Port::reads_own)), and neither reading nor writing
//! the node instance's state, is joined to what the edges of the ports it reads and writes join it
//! to, and to its node instance by nothing. Where that makes it another section's, both sections
//! hold the node instance, of the one id, declaration and knobs, each with the functions it runs
//! ([`crate::pipeline::Half`]) on an object of its own, so no state crosses: the one reads what
//! the other gives as any section reads another's node instance, the node instance arriving there
//! under a name of the system's (`INSTANCE of its own`). A node instance with no such function is
//! split as ever.
//!
//! Outputs made by different sections are asynchronous to each other: where two or more sections
//! that run something (not made only of input nodes) make the pipeline's outputs, each of them is
//! a producer, its outputs reaching the caller's section as an asynchronous edge's values do,
//! through a node instance standing for each output (`output NAME`); in a run in which none arrived
//! the output holds the last value that did (the empty value before the first). What makes outputs
//! that must arrive together is one section: they are one group's, whose makers are one section, or
//! joined by ordinary edges. The caller's section then holds those node instances and the rest.
//!
//! Two producers provably in lockstep are one: the asynchronous edges between them are ordinary
//! ones of one section, fused by the rules of fusion ([`crate::lockstep`]).
//!
//! One rule says when a section runs and what a reader of it misses, whichever section it is. A
//! section runs when it has a next value and someone wants that ([`queue::Line::is_wanted`]): a
//! section reading it with room for one, or the caller asking for what its own section makes. It
//! has one always where a function of it keeps something from run to run or states no purity, or a
//! late edge of it does; else what it gives follows from what it reads, and it has one once
//! something of that is new ([`run::Runs`]): a value or another wish arriving, an input set, a knob
//! or a switch, all of it before its first run. Till then it stands. A reader that holds nothing of
//! what it was given (one new, or begun again) is given that again by a section that stands, it
//! alone and under the number it had ([`queue::Line::owes`]); of changes, what the section's node
//! instances that keep something gave is given it by them, told so ([`crate::Anew`]). A reader has
//! room while fewer values wait for it than its edges let, the knob `waiting` of each ([`KNOBS`],
//! one by default: the section is one value ahead of it and nothing queues); several edges from one
//! section into another are taken together, so the smallest holds. Of several readers one wanting
//! is enough: a slower one holds nobody. What a reader has not taken waits for it: with as many
//! waiting as may, a value of changes joins the newest of them, none lost, and any other replaces
//! the oldest, counted ([`queue::Queue::put`], [`CompiledPipeline::replaced`]); with `waiting=inf`
//! none is. An observation is no reader: it wants a value only of a section nothing else reads.
//! What a section's readers ask of it is no value it reads ([`crate::asking`]): hearing it wants no
//! next one of theirs, so two sections joined both ways do not drive each other; it runs itself,
//! whatever its readers have room for, once another section asks for something else than stood. A
//! function running apart from its node instance's others that only says what the node instance
//! wants of such a one makes nobody run either by what it reads of its node instance or is told by
//! its source ([`queue::Reads::Own`]): it runs where the node instance's others are read, once at
//! first and then whenever something it reads is new. The caller's section runs each time it is
//! asked, so what it gives is new by the same rule and not by its running: a value made of nothing
//! new it does not give again, unless a reader lacks it.
//!
//! So a section nothing that runs reads (only an output not asked for does, [`crate::compile`],
//! itself or through other producers) starts no run ([`producer::mark_read`]). Of what a section
//! gives that runs for something else, what nothing reads is not made ([`demand`]). Producers so
//! feed producers to any depth, in chains, trees and cycles. No section needs a value for its first
//! run, so on a cycle none waits for another's: each runs as the next wants what it makes, and
//! where each has a value waiting for the next, all stand until a reader outside the cycle wants
//! one. As a pipeline settles ([`CompiledPipeline::settle`]) a section's first run does wait for
//! the first of what it reads, but on a cycle. The caller's pipeline owns every producer, and
//! dropping it stops them all. An input node in a producer's section is set by the caller as in its
//! own section, in every section holding it; the value reaches each one's next run, the last where
//! several were set since a run began, the caller never waiting for a run under way. What is said
//! of its values ([`crate::asking`]) is set with them, so that no run takes the one without the
//! other.
//!
//! A section made only of input nodes runs nothing: the caller is its producer, each value it sets
//! joining the values waiting for each section reading it in the same way. A section made only of
//! gates is an asynchronous node instance with an asynchronous input (the gates of an asynchronous
//! edge, [`crate::gate`]): only a value arriving is new to it (or what it reads failing), its first
//! run no exception, each value crossing once, in order, and what it is owed again its own producer
//! owes it. A value joining what a section waiting for something new reads wakes it, and the
//! producers it reads start once it is started.
//!
//! A group read asynchronously ([`crate::groups`]) arrives whole: the node instances its joining
//! section joins are one section, as are the gates its joined value passes into one reader, so its
//! members are of one run, given and taken together. One joining input nodes alone is refused: the
//! caller sets them one at a time.
//!
//! The input taking an asynchronous edge must declare it ([`crate::Port::asynchronous`]);
//! binding one to any other is a type mismatch. A producer that fails gives its failure to the
//! sections reading it (their pipelines fail, as for a crash in them), and so on to the caller's. A
//! knob of a producer's node instance, at any depth, is changed by the thread asking, between two
//! of its runs; the values already waiting still arrive, as they were made (open functions
//! with the knobs their node instances' state was made with, which cross beside it).
//!
//! A type may state that its values are changes and how two of them join ([`Port::changes`],
//! [`crate::ChangesJoin`]): then a run of a section reading it takes every value waiting, joined by
//! that join in one call ([`queue::Queue::take`]), not only the oldest, so a reader slower than its
//! writer loses none; an output another section makes holds no change twice (in a run in which none
//! arrived, the empty value); an input node of such a type in a producer's section, set several
//! times since a run began, takes them all, joined, and the empty value in a run after one in which
//! nothing was set. That join is the only one. Across a recompile or a feature switch every
//! section, the caller's as a producer's, goes on whatever its node instances are then, by one rule
//! ([`sections`]): state goes with its node instance and a value waiting with its edge, where a
//! section gains or loses node instances, two become one or one two; only what is made of what is
//! made otherwise starts over. A value carries the switches it was made since, so what a switch
//! makes otherwise starts over the state made of it in every section, as it arrives
//! ([`crate::compile::Since`]). State begun again is given the input filling it whole, so the
//! changes of that input still on their way to it, however many edges back, carry its node
//! instance's name ([`queue::Mark`]) and are none for it as they arrive, whatever else takes them;
//! so do those an input node or a late edge of a section before still holds ([`queue::Begun`]).
//! What a source gives whole comes after what waits for a section and replaces none of it, since
//! readers that did not begin again have that still to take. Changes made of nothing (a
//! constant's), which no input fills, their maker gives again, however many edges back, none for
//! whatever did not begin again. While it works a section may ask whether a newer value waits for
//! it ([`crate::Io::newer_waits`]); one that never asks pays nothing.
//!
//! A value made on a device crosses as the buffer it is in where every section reading it reads it on
//! that back end alone ([`queue::Crossing`]): nobody waits for it to be read back, and nobody writes
//! it there again. The reader says so as it runs, per output, and the maker goes by that from its
//! next run on; else, and for changes and what the host reads, its words cross. Whoever holds the
//! buffer keeps it as it is: its maker writes it again only once the last reader let it go
//! ([`CompiledPipeline`]'s spare buffers), and the device runs what it was given in order, so never
//! under work reading it. All sections of a pipeline so share one back end per device and API.
//!
//! A type with neither an empty value nor a stored form, or open functions whose type states
//! no empty value, is a type mismatch on an asynchronous edge, as on a late one.
//!
//! Open functions cross as the state of the node instances they are made over ([`open::closure`]:
//! the source and every node instance they call, at any depth): the producer hands on those node
//! instances' state words as they stand when its run ends ([`CompiledPipeline::closure_words`]),
//! and the reading pipeline makes the same node instances again from the library, their open
//! functions only, giving them the words that arrived at the start of each run; with none, the
//! empty value of the type. A stored value those functions read is part of that state: its stored
//! words follow the node instances', once however many of them read it, and the reading pipeline
//! gives it to them as it arrived. The words are the same however they travel, so a gate can carry
//! them as any stored value. Open functions they call through a late edge are called as the sending
//! pipeline holds them (over its source's state as the run before ended), through an asynchronous
//! edge as they arrived there: those node instances made again cross too, and whether each such
//! call holds its type's empty value crosses after the stored values, so the reading pipeline calls
//! what the sender would have called when it sent them.
//!
//! Not yet: the node instances made again follow a knob changed on the producer's node instance
//! only when the pipeline is compiled anew.

mod demand;
mod open;
mod sectioned;
mod producer;
mod queue;
mod run;
mod sections;
mod whole;

pub(crate) use open::{handed, stored_beside};
pub(crate) use crate::pipeline::closure::{Called, Gift, HandedClosure, empties, values};
pub(crate) use sectioned::{AsyncEdge, Split, Together, split};
pub use producer::AskedInRuns;
pub use producer::Paused;
pub(crate) use producer::{Lines, Instead, Producer, RunsOn, Sets, asked_in_runs, hold_all, hold_first, mark_read, release_first, restart, round, settled, stand_in, standing, tasks};
pub(crate) use queue::{Begun, Crossing, Mark, News, NodeInstances, OfPorts, SectionId, There, Words, waiting};
pub(crate) use crate::pipeline::waiting::KNOBS;
pub(crate) use run::{Arrival, ComesFrom, Feed, Gives, Taken, Tap, arrive_as, arrived_there, feeds, takes_there};
