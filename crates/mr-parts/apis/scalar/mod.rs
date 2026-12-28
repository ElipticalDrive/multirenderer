//! Scalar Rust on the host's processor: the node's own Rust object is its code, values
//! are Rust values, open functions are trait objects called at run time, except in code built
//! together, where they are compiled in.
//!
//! Code compiled together. A function whose reads are fused is built: Rust source calling the
//! nodes' own element functions, written for the group and compiled by `rustc` (the one
//! those libraries were built with) into a library linked against the very `mr_core` and `mr_parts`
//! libraries the process has loaded, and against each other library it has loaded that the source
//! names ([`linked`]: nodes may lie in one of their own), then loaded into it. Built once per source and cached
//! next to those libraries (`mr-builds/`, a directory per key of the toolchain), keyed by the
//! source, rustc's version, the libraries' contents and, for a build for the machine
//! ([`Plan::for_machine`]: compiled with `-C target-cpu=native`), what that names here; the key
//! is built in and checked on loading, and a build is refused once a library the process runs
//! was replaced on disk. The first build of a process removes the builds of other libraries,
//! which nothing that may still build can load. Each is listed under its key with what it is
//! of (a file beside it) and can be removed alone, unless this process has loaded it. All
//! APIs' kept builds stay under the user's one size limit (`mr_core::BUILDS_LIMIT`): adding one
//! removes the least recently used of them (`mr_core::trim_kept`).
//!
//! What parts state for it, as their `scalar` code (`MODULE::{name, ...}`, the module by
//! `module_path!()`, each name a `pub` `#[inline]` function there or a path to one there ending in
//! its name, `TYPE::<A, B>::name`; lines `$with FEATURE`,
//! `$else`, `$end` around it choose the module by the features the node is made with, lines
//! `$holds PORT.PART` by the parts of their types its ports' values hold (a generic element
//! function needs none: the build's `at` and `collect` of the type holding them choose its
//! parameters); `#[inline]` lets the build
//! compile it into its caller):
//! - a node: per function it names, `fn NAME(instance, INDEX, ARGS, WRITES) -> E`, one rule
//!   per fact it states:
//!   - where its code chooses by what its inputs offer, its choices first: a value of the
//!     `mr_core::Choices` type of them (in the order of `mr_core::offers_chosen`), so each is a
//!     constant in the code built;
//!   - its node's Rust object next, `&NodeInstance`, or `&mut NodeInstance` if it writes state;
//!   - INDEX by its domain: over a grid `px: [u32; 2], extent: [u32; 2]` (its index, column and
//!     row, and the grid's width and height); over items `i: u32, count: u32, area: [u32; 2]`
//!     (the item's index, the number of items and the width and height of the grid it scatters
//!     into first, `[0, 0]` when none); once a run none (one call, at index 0 of a grid one
//!     wide and high);
//!   - ARGS one per input it reads, in the order of its reads: `&E` (the value at its own index) for a
//!     read at its own index, the carried value `&V` otherwise; `Option` of either for an
//!     input that need not be connected or exists only with a feature, `None` where the
//!     node is made without it (the read its declaration lost, `mr_core::Knobs::left_out`);
//!   - its first write of one value at its own index is the value returned (`()` if none);
//!     WRITES one per other output write, in write order, each the sink it puts into: `&mut
//!     mr_core::Emitted<E>` (one value at its own index: exactly one per call; emitted items: any
//!     number), and for a scatter `&mut` the sink of its combine, `mr_core::Nearest<E>`,
//!     `mr_core::Unique<E>` or `mr_core::Combined<E>` (where the system asks, the built code hands
//!     it the keys that won, `mr_core::Group::put_keys`; a node's own `call` does so through
//!     `mr_core::Io::write_keys`);
//! - a node's function written in one of the two forms (`mr_core::Signature`, by the attribute
//!   `mr_macros::functions`): `fn NAME(&self, CHOICES, EXTENT, ARGS)`, its choices and the
//!   extent `[u32; 2]` of what it gives only where it takes them, ARGS as above but an input read
//!   at its own index as its edge type's `own(&E)` of the value there (what answers the type's
//!   functions for that cell), and the set it runs over as its edge type's `items(&V)`; one giving
//!   a closure over a grid is asked at `px` (`NAME(..)(px)`), one over items once, before the loop,
//!   its closure called with each item's index and WRITES, one giving open functions gives its value of them as above, and one
//!   called one at a time (`&mut self`) gives its output's value;
//! - a function running its calls in bands (`mr_core::FnDecl::band` above 1): none; its
//!   node's own `call` runs the bands in order, each as a loop over its calls (it reads nothing
//!   at its own index, so nothing is built for it);
//! - an edge type: `at(&V, usize) -> &E`, the value at an index of a grid (row by row);
//!   `collect(Vec<E>) -> V`, the value of the elements written, in order;
//!   `empty() -> E`, what an index of a grid scattered into holds where nothing lands;
//!   `items(&V)`, the set as a function written from its signature asks it by the item
//!   (`mr_parts::formed::Items`);
//!   `len(&V) -> usize`, the number of items of a value a function runs over;
//!   `own(&E) -> W`, where a function written in one of the two forms reads it at its own index:
//!   the element as what its reader asks, implementing the type's trait and handed by value;
//!   `view(&V) -> &W`, where stated, the form its built code reads a value in: every value
//!   read is bound through it, so `at`, `len` and a function taking the whole value take `&W`. Of a
//!   type whose elements hold parts, `at` and `view` are of the set held, named in the port's code:
//!   a function generic over the set is given its type by what it reads;
//! - a node giving open functions: per such function, `fn NAME(instance, ARGS) -> V`, `V`
//!   its own value of them (implementing its edge type's trait), ARGS as above (never at its
//!   own index), but an input it calls taken by value, generic over its edge type's trait (the
//!   build passes a reference, the node instance's own `call` the carried value); a build calling
//!   them makes it once before its loop, from what it calls made the same way, so the caller's
//!   generic element function is compiled with the provider's own type and its calls inlined.
//!   Its node instance's own `call` gives `NAME(self, ...)` as the dynamic code, so the two cannot
//!   differ. `V` answers every set of parts of its type that is asked, whatever its output
//!   holds (its trait implemented generically over the set, if the trait names one): a caller
//!   taking fewer calls it as it is, nothing put around it. One fixed to a set fails the build
//!   of a caller asking another, which says so by the provider's name;
//! - an open edge type: `open(&V) -> &dyn Trait`, the carried value as its dynamic code, for an
//!   open read the build does not make in place (its trait implemented for `&T`, so a value
//!   made in place is passed by reference); one stating parts that follow
//!   ([`mr_core::Follows`]): `given(T, bits) -> U`, a provider's own value made in place given
//!   those of them its output holds and it does not give (the bits), its calls compiled in
//!   alike.
#[cfg(test)]
mod tests;
pub mod extension;

use std::collections::HashMap;
use std::env::consts::DLL_EXTENSION;
use std::fmt::Write as _;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use mr_core::{
    Access, ApiDecl, ApiFacts, BUILDS_LIMIT, Backend, Bind, Built, Cache, Combine, Domain, DynInstance, Group, Invalid, Io,
    Need, Out, Plan, Reach, Read, Tie, Write, kept_limit,
    on_disk::{Files, beside, of_file, place, touch},
    trim_kept, Why,
};

use crate::libraries::{Running, running, rustc, unstarted};

struct Scalar;

/// What a build exports: the function, called with its bindings.
type Entry = for<'a, 'b> fn(&'a mut Group<'b>);

/// A loaded build's entry, and how it was found or made. Builds are never unloaded.
struct Loaded(Entry, Origin);

use mr_core::code_item as item;

/// The element function of function `f` of node instance `n` (its code's lines chosen by the
/// features the node is made with: `$with FEATURE`, `$else`, `$end`; `$knob.NAME` the value of a
/// knob needing recompilation reaching it, as in `NAME::<$knob.NAME>::f`; see [`mr_core::chosen`]).
fn element(plan: &Plan, n: usize, f: usize) -> Result<String, String> {
    let instance = &plan.instances[n];
    let name = instance.decl.functions[f].name;
    let holds = |port: &str, part: &str| match instance.decl.inputs.iter().find(|p| p.name == port) {
        Some(p) => instance.knobs.holds(p.role(), part),
        None => instance.decl.outputs.iter().find(|p| p.name == port).is_some_and(|p| instance.knobs.gives(p.role(), part)),
    };
    let offered = |input: &str, name: &str| {
        instance.decl.inputs.iter().find(|p| p.name == input).is_some_and(|p| instance.knobs.offers(p.role(), name))
    };
    let chosen = |c| mr_core::chosen(c, offered, |x| instance.knobs.with(x), holds, |l| mr_core::lists::numbers(&instance.decl.inputs, l), |k| instance.knobs.recompiled(k));
    let code = instance.decl.code("scalar").map(chosen).transpose()?;
    if let Some(why) = instance.knobs.undeclared(&instance.decl) {
        return Err(why);
    }
    let code = code.as_deref().map(str::trim);
    item(code, name).ok_or(format!("`{}` states no scalar element function", plan.name(n, f)))
}

/// The choices of node instance `n`'s code by what its inputs offer, as the first argument of its
/// element functions (a value of a `mr_core::Choices` type, the first choice outermost, and a
/// comma); empty where it chooses by nothing.
fn choices(plan: &Plan, n: usize) -> String {
    let instance = &plan.instances[n];
    let on = mr_core::offers_chosen(&instance.decl.inputs, &instance.knobs);
    if on.is_empty() {
        return String::new();
    }
    let made = on.iter().rev().fold("::mr_core::No".to_string(), |inner, &on| {
        format!("::mr_core::{}({inner})", if on { "On" } else { "Off" })
    });
    made + ", "
}

/// Edge type function `name` (`at` or `collect`) of the type in `slot`.
fn port_fn(plan: &Plan, slot: usize, name: &str) -> Result<String, String> {
    named_fn(&plan.ports[slot], name)
}

/// Edge type function `name` of `port`'s type.
fn named_fn(port: &mr_core::Port, name: &str) -> Result<String, String> {
    let found = port.code.iter().filter(|(a, _)| *a == "scalar").find_map(|(_, c)| item(Some(c), name));
    found.ok_or(format!("type `{}` states no scalar `{name}`", port.category_name()))
}

/// Of open function `f` of node instance `n`: its type's `given` and the bits of the parts it gives
/// itself on the output `f` writes ([`mr_core::Follows`]), where it gives any there.
fn given(plan: &Plan, n: usize, f: usize) -> Result<Option<(String, mr_core::PartBits)>, String> {
    let instance = &plan.instances[n];
    let Some(port) = instance.decl.functions[f].writes.iter().find_map(|w| match *w {
        Write::Output { port, how: Out::Callable } => Some(port),
        _ => None,
    }) else {
        return Ok(None);
    };
    match instance.knobs.given_out(&instance.decl.outputs[port]) {
        0 => Ok(None),
        bits => Ok(Some((port_fn(plan, instance.slots[port], "given")?, bits))),
    }
}

/// Whether `slot` holds a value of open functions.
fn open(plan: &Plan, slot: usize) -> bool {
    let port = plan.writer_port(slot);
    plan.writer.get(&slot).is_some_and(|&(p, g)| plan.out_kind(p, g, port) == Out::Callable)
}

/// The bits of the parts input `input` of `instance` holds, and of those its code takes: those it
/// asked for ([`mr_core::Knobs::asked`]) and those stated (features, on for it where
/// held: [`mr_core::Parts::stated`]), all where it carries the value on. Code not
/// asking takes the value as holding no part (an observed edge or another reader asks for more
/// than the node reads), as its node's own code narrows it; a node whose functions are read from
/// their signatures ([`mr_core::Formed::by_path`]) asks for what its port says it reads, with the
/// features it is made with.
fn taken(instance: &mr_core::PlanInstance, input: usize) -> (mr_core::PartBits, mr_core::PartBits) {
    let port = &instance.decl.inputs[input];
    let Some(parts) = &port.parts else { return (0, 0) };
    let carried = instance.decl.outputs.iter().any(|o| o.carries.contains(&port.name));
    let held: Vec<&str> = instance.knobs.held_in.iter().filter(|&&(i, _)| i == input).map(|&(_, p)| p).collect();
    let formed = instance.decl.functions.iter().any(|f| f.formed.is_some_and(|f| f.by_path.is_some()));
    let made_with = |f: &mr_core::Feature| !instance.knobs.without.contains(&f.name);
    let declared = |p: &str| formed && port.reads.iter().any(|(part, f)| *part == p && f.as_ref().is_none_or(made_with));
    let taken = held.iter().copied().filter(|p| carried || declared(p) || instance.knobs.asked(port.role(), p));
    let held = parts.bits(held.iter().copied());
    (held, parts.bits(taken) | held & parts.stated_bits())
}

/// Why function `f` of node instance `n` cannot be built together, if it cannot: what the build
/// needs that its parts do not state. `reader`: the function built, whose writes the build makes
/// (a writer computed in place writes only its one returned value); `fused`: the slot of a read
/// asked to be fused, not yet in [`Plan::inline`].
fn buildable(plan: &Plan, n: usize, f: usize, reader: bool, fused: Option<usize>) -> Result<(), String> {
    let instance = &plan.instances[n];
    let decl = &instance.decl.functions[f];
    // A node stating no scalar code runs by its node instance's object alone; what code it states
    // has the element item under every choice (the declaration check `meta::use_misfit`).
    element(plan, n, f)?;
    if decl.domain == Domain::Open && reader {
        let name = plan.name(n, f);
        return Err(format!("`{name}` gives open functions, made only inside its callers"));
    }
    // Never asked: a band reads nothing at its own index, so it has no fused read.
    if decl.band > 1 {
        let name = plan.name(n, f);
        return Err(format!("`{name}` runs its calls in bands, which its node instance's own `call` runs"));
    }
    if decl.takes_timer() {
        let name = plan.name(n, f);
        return Err(format!("`{name}` takes a timer, which its node instance's own `call` is given"));
    }
    if decl.formed.is_some_and(|f| f.anew) {
        let name = plan.name(n, f);
        return Err(format!("`{name}` takes that readers begin over, which its node instance's own `call` is given"));
    }
    // What each use takes of its port's type is stated: the declaration check.
    let stated = |slot: usize, item: &str| {
        port_fn(plan, slot, item).map(drop).expect("stated, or refused by the declaration check `meta::use_misfit`")
    };
    if let Domain::Items { input } = decl.domain
        && reader
    {
        let slot = instance.bound[input].ok_or(format!("`{}` runs over no items", plan.name(n, f)))?;
        stated(slot, "len");
    }
    for r in &decl.reads {
        let Read::Input { input, how } = *r else { continue };
        let Some(slot) = instance.bound[input] else { continue };
        let (held, taken) = taken(instance, input);
        if held != taken {
            port_fn(plan, slot, "narrow")?;
        }
        if plan.inline.contains(&(n, f, input)) || fused == Some(slot) {
            continue;
        }
        if how == Access::AtOwn {
            stated(slot, if decl.asks_items() { "items" } else { "at" });
        } else if how == Access::Calls && open(plan, slot) {
            stated(slot, "open");
        }
    }
    if !reader {
        return Ok(());
    }
    for w in &decl.writes {
        // One nothing reads too: its type's code says what the list its code writes is of.
        let Some((port, how)) = w.output() else { continue };
        let slot = instance.slots[port];
        match how {
            Out::One if decl.gives_finished() => {}
            Out::One | Out::Emit => stated(slot, "collect"),
            Out::Scatter(_) => {
                stated(slot, "empty");
                stated(slot, "collect");
            }
            Out::Whole(_) | Out::Callable => unreachable!("a whole grid, or open functions of a function not open: refused by `meta::use_misfit`"),
        };
    }
    Ok(())
}

/// Function `f` of node instance `n` and the writers computed in its build, each once, it first.
fn computed(plan: &Plan, n: usize, f: usize) -> Vec<(usize, usize)> {
    let mut all = vec![(n, f)];
    let mut next = 0;
    while let Some(&(n, f)) = all.get(next) {
        next += 1;
        for (input, slot) in plan.instances[n].bound.iter().enumerate() {
            if let Some(slot) = slot
                && plan.inline.contains(&(n, f, input))
                && !all.contains(&plan.writer[slot])
            {
                all.push(plan.writer[slot]);
            }
        }
    }
    all
}

/// Why the build of function `f` of node instance `n` failed, `why` being rustc's messages: where a
/// bound is not met (E0277) and providers of open functions of a type with parts are compiled in,
/// led by their names, one fixed to a set of parts being such a failure. Which set a provider's own
/// value answers stands in its Rust alone, so nothing tells it before rustc does.
fn failed(plan: &Plan, n: usize, f: usize, why: String) -> String {
    let parted = |&(p, g): &(usize, usize)| {
        let decl = &plan.instances[p].decl;
        decl.functions[g].writes.iter().any(|w| {
            matches!(*w, Write::Output { port, how: Out::Callable } if decl.outputs[port].parts.is_some())
        })
    };
    let made = computed(plan, n, f).into_iter().skip(1).filter(parted);
    let named: Vec<String> = made.map(|(p, g)| format!("`{}`", plan.name(p, g))).collect();
    if named.is_empty() || !why.contains("error[E0277]") {
        return why;
    }
    format!(
        "a bound is not met with the open functions of {} compiled in: a provider's own open functions \
         answer every set of parts asked, never one alone\n{why}",
        named.join(", ")
    )
}

/// What the build of function `f` of node instance `n` is of, as the list of kept builds says: it
/// and the writers computed in it, each with its element function, and the machines it is made
/// for.
fn described(plan: &Plan, n: usize, f: usize) -> String {
    let named: Vec<String> = computed(plan, n, f)
        .iter()
        .map(|&(n, f)| {
            let code = element(plan, n, f).unwrap_or_default();
            format!("{} ({})", plan.name(n, f), code.trim_start_matches(':'))
        })
        .collect();
    let made_for = if plan.for_machine { "this machine" } else { "any machine" };
    format!("{}, for {made_for}", named.join(" + "))
}

/// The arguments `args`, each of one of `inputs`, with those of a list's members as one, in their
/// order, as `list` makes it of the argument the list itself has and of its members'.
fn listed(inputs: &[mr_core::Port], args: Vec<(usize, String)>, list: fn(String, Vec<String>) -> String) -> Vec<String> {
    let of_list = |i: usize| {
        let of = mr_core::lists::member(inputs[i].name).map_or(inputs[i].name, |m| m.0);
        inputs.iter().position(|p| p.list && p.name == of)
    };
    let mut all: Vec<String> = vec![];
    // The list the last arguments are of: the argument it has itself, and its members' so far.
    let mut open: Option<(usize, String, Vec<String>)> = None;
    for (i, arg) in args {
        let of = of_list(i);
        if open.as_ref().map(|o| o.0) != of {
            all.extend(open.take().map(|(_, own, members)| list(own, members)));
            open = of.map(|l| (l, String::new(), vec![]));
        }
        match &mut open {
            Some((l, own, _)) if *l == i => *own = arg,
            Some((_, _, members)) => members.push(arg),
            None => all.push(arg),
        }
    }
    all.extend(open.map(|(_, own, members)| list(own, members)));
    all
}

/// A list's members as code written per index takes them: pairs of a member's and the rest, `()`
/// after the last, so code over any number of them is compiled for those there are.
fn pairs(_: String, members: Vec<String>) -> String {
    members.iter().rev().fold("()".to_string(), |rest, member| format!("({member}, {rest})"))
}

/// A list's members as a function written in one of the two forms takes them, items of one type
/// ([`crate::formed::Among`]); without a member the list's own argument `own`, none.
fn among(own: String, members: Vec<String>) -> String {
    let Some(last) = members.len().checked_sub(1) else { return own };
    let library = module_path!().split("::").next().expect("the crate's own name, first");
    let of = format!("::{library}::formed::Among");
    let item = |(k, member): (usize, &String)| {
        let first = if k == last { member.clone() } else { format!("{of}::This({member})") };
        (0..k).fold(first, |rest, _| format!("{of}::Rest({rest})"))
    };
    format!("[{}]", members.iter().enumerate().map(item).collect::<Vec<_>>().join(", "))
}

/// The call of `call`, the element function of function `f` of node instance `n`, with its node
/// instance `me`, its index `index` (none: empty) and its arguments `args`. One written per index
/// takes its choices, its node instance, its index and its arguments; one written in one of the
/// two forms ([`mr_core::Signature`]) its node instance, its choices, the parts what it gives holds
/// and the extent where it takes them and its arguments, and over a grid gives a closure, asked at
/// the cell; over items one asked once ([`source`]).
fn called(plan: &Plan, n: usize, f: usize, call: &str, me: String, index: &str, args: Vec<String>) -> String {
    let decl = &plan.instances[n].decl.functions[f];
    let chosen = choices(plan, n);
    let chosen = chosen.trim_end_matches(", ");
    let some = |s: &str| (!s.is_empty()).then(|| s.to_string());
    match decl.formed {
        None => {
            let args = some(chosen).into_iter().chain([me]).chain(some(index)).chain(args).collect::<Vec<_>>().join(", ");
            format!("{call}({args})")
        }
        Some(form) => {
            // Taking them where its node chooses by nothing, it is given none.
            let chosen = form.choices.then(|| some(chosen).unwrap_or("::mr_core::No".to_string()));
            let extent = form.extent.then(|| "extent".to_string());
            // A constant set, by the type of the output it gives holding what that holds.
            let held = form.held.map(|gives| {
                let instance = &plan.instances[n];
                let port = instance.decl.outputs.iter().position(|o| o.name == gives).expect("an output of its node");
                format!("{}()", port_fn(plan, instance.slots[port], "none").unwrap_or_else(|why| panic!("{why}")))
            });
            let args = [me].into_iter().chain(chosen).chain(held).chain(extent).chain(args).collect::<Vec<_>>().join(", ");
            let at = if matches!(decl.domain, Domain::Grid(_)) { "(px)" } else { "" };
            format!("{call}({args}){at}")
        }
    }
}

/// Rust source of the build of function `f` of node instance `n`, and what its bindings are bound
/// to. Made from the function's facts, one rule per fact: its domain gives the loop and the index
/// passed, each read its argument (a fused one computed in place by its writer's element
/// function, called first), each write its argument and how its value is made after the loop.
fn source(plan: &Plan, n: usize, f: usize) -> Result<(String, Vec<Bind>), String> {
    struct Gen<'p> {
        plan: &'p Plan,
        binds: Vec<Bind>,
        pre: String,
        /// Locals made so far in the loop's body.
        locals: usize,
        /// The names of the locals made before the loop, each saying what it holds and its form.
        made: Vec<String>,
    }
    impl Gen<'_> {
        /// The index of the binding `b`, bound once.
        fn bound(&mut self, b: Bind) -> usize {
            self.binds.iter().position(|x| *x == b).unwrap_or_else(|| {
                self.binds.push(b);
                self.binds.len() - 1
            })
        }
        /// The local `name`, holding `value`, made before the loop once.
        fn once(&mut self, name: String, value: String) -> String {
            if !self.made.contains(&name) {
                writeln!(self.pre, "    let {name} = {value};").unwrap();
                self.made.push(name.clone());
            }
            name
        }
        /// The local holding input `slot` as bound, in the form `get` gives (`input`, or
        /// `input_if`, an `Option`): one per form.
        fn input(&mut self, slot: usize, get: &str) -> String {
            let k = self.bound(Bind::Input(slot));
            // A type stating a `view` is read through it, as the form its code takes.
            let view = port_fn(self.plan, slot, "view").ok();
            match (view, get == "input_if") {
                (Some(view), true) => self.once(format!("b{k}_if"), format!("g.{get}({k}).map({view})")),
                (Some(view), false) => self.once(format!("b{k}"), format!("{view}(g.{get}({k}))")),
                (None, true) => self.once(format!("b{k}_if"), format!("g.{get}({k})")),
                (None, false) => self.once(format!("b{k}"), format!("g.{get}({k})")),
            }
        }
        /// The local holding the object of node instance `n`, taken once: `instance_mut` where the
        /// function built writes its state.
        fn instance(&mut self, n: usize, get: &str) -> String {
            let k = self.bound(Bind::State(n, 0));
            let name = format!("b{k}");
            if !self.made.contains(&name) {
                let mutable = if get == "instance_mut" { "mut " } else { "" };
                writeln!(self.pre, "    let {mutable}{name} = g.{get}({k});").unwrap();
                self.made.push(name.clone());
            }
            name
        }
        /// A local holding the value bound to `slot` narrowed by `narrow` to the parts `taken`
        /// (an `Option` where `optional`): narrowed once per set taken, a local per form.
        fn narrowed(&mut self, slot: usize, narrow: &str, taken: mr_core::PartBits, optional: bool) -> String {
            let k = self.bound(Bind::Input(slot));
            let value = self.once(format!("v{k}_{taken}"), format!("g.value_if({k}).map(|v| {narrow}(v, {taken}))"));
            let down = "v.downcast_ref().expect(\"narrowed\")";
            // As the type holding the parts it was narrowed to.
            let view = named_fn(&self.plan.ports[slot].holding(taken), "view");
            let down = view.map_or(down.to_string(), |view| format!("{view}({down})"));
            let (form, got) = if optional { ("_if", "") } else { ("", ".expect(\"a value this run\")") };
            self.once(format!("n{k}_{taken}{form}"), format!("{value}.as_ref().map(|v| {down}){got}"))
        }
        /// The value in `slot` as its reader's code takes it: the value bound there, or the
        /// element `inlined` (a local) its writer computes in place; where it holds more parts
        /// than taken (`held`, `took`), narrowed to those (a value by its type's `narrow`, an
        /// element by its `to`, pinned by the `at` of the type holding the parts taken), as its
        /// node's own code narrows it.
        fn taken(&mut self, slot: usize, get: &str, (held, took): (mr_core::PartBits, mr_core::PartBits), optional: bool, inlined: Option<(&str, &mut String)>) -> Result<String, String> {
            match inlined {
                Some((e, _)) if held == took => Ok(e.to_string()),
                Some((e, body)) => {
                    let to = port_fn(self.plan, slot, "to")?;
                    let at = named_fn(&self.plan.ports[slot].holding(took), "at")?;
                    let k = self.locals;
                    self.locals += 1;
                    writeln!(body, "        let a{k} = typed({at}, {to}(&{e}));").unwrap();
                    Ok(format!("a{k}"))
                }
                None if held == took => Ok(self.input(slot, get)),
                None => {
                    let narrow = port_fn(self.plan, slot, "narrow")?;
                    Ok(self.narrowed(slot, &narrow, took, optional))
                }
            }
        }
        /// The arguments of function `f` of node instance `n` after its node and index, one per
        /// input it reads, in the order of its reads, a list's members one ([`listed`]); a fused
        /// read's value made by a statement pushed onto `body` first.
        fn args(&mut self, n: usize, f: usize, body: &mut String) -> Result<Vec<String>, String> {
            let plan = self.plan;
            let instance = &plan.instances[n];
            let decl = &instance.decl.functions[f];
            let mut args = vec![];
            // An input not given: of open functions, none of the dynamic code its type gives
            // (`open`), the code taking it being generic over what is given.
            let none = |input: usize| {
                let port = instance.decl.inputs[input].holding(taken(instance, input).1);
                named_fn(&port, "open").map_or("None".to_string(), |open| format!("absent({open})"))
            };
            for input in decl.takes() {
                let port = &instance.decl.inputs[input];
                // A read its features left out: not given.
                if instance.knobs.left_out.contains(&(decl.name, input)) {
                    args.push((input, none(input)));
                    continue;
                }
                let Some(how) = decl.reads.iter().find_map(|r| match *r {
                    Read::Input { input: i, how } if i == input => Some(how),
                    _ => None,
                }) else {
                    continue;
                };
                let optional = port.need != Need::Always;
                let Some(slot) = instance.bound[input] else {
                    args.push((input, none(input)));
                    continue;
                };
                let get = if optional { "input_if" } else { "input" };
                let (held, took) = taken(instance, input);
                // An input existing only with a feature is given as one that may be left out.
                let feature = !optional && !port.only_with.is_empty();
                let arg = if plan.inline.contains(&(n, f, input)) {
                    let (p, g) = plan.writer[&slot];
                    let value = self.value(p, g, body)?;
                    // Open functions are made whole before the loop and answer whatever set of
                    // parts is asked; an element is made in it, holding what its slot holds.
                    let value = match plan.instances[p].decl.functions[g].domain == Domain::Open {
                        true => format!("&{value}"),
                        false => {
                            let value = self.taken(slot, get, (held, took), optional, Some((&value, &mut *body)))?;
                            // A function written in one of the two forms asks its field at the cell.
                            match decl.formed {
                                Some(_) => format!("{}(&{value})", named_fn(&plan.ports[slot].holding(took), "own")?),
                                None => format!("&{value}"),
                            }
                        }
                    };
                    if optional { format!("Some({value})") } else { value }
                } else if how == Access::AtOwn && decl.asks_items() {
                    // The set it runs over, asked by the item.
                    let items = named_fn(&plan.ports[slot].holding(took), "items")?;
                    let v = self.taken(slot, get, (held, took), optional, None)?;
                    format!("{items}({v}{})", if optional { ".expect(\"items this run\")" } else { "" })
                } else if how == Access::AtOwn {
                    // At its index of the value as its code takes it: the `at` of the type
                    // holding the parts taken.
                    let at = named_fn(&plan.ports[slot].holding(took), "at")?;
                    let v = self.taken(slot, get, (held, took), optional, None)?;
                    let i = "i";
                    let cell = if optional { format!("{v}.map(|v| {at}(v, {i}))") } else { format!("{at}({v}, {i})") };
                    match (decl.formed, optional) {
                        (None, _) => cell,
                        (Some(_), optional) => {
                            let own = named_fn(&plan.ports[slot].holding(took), "own")?;
                            if optional { format!("{cell}.map({own})") } else { format!("{own}({cell})") }
                        }
                    }
                } else if open(plan, slot) {
                    // Called through its value as its code takes it: the dynamic code (`open`)
                    // of the open type holding the parts taken.
                    let dynamic = named_fn(&plan.ports[slot].holding(took), "open")?;
                    let v = self.taken(slot, get, (held, took), optional, None)?;
                    if optional { format!("{v}.map({dynamic})") } else { format!("{dynamic}({v})") }
                } else {
                    self.taken(slot, get, (held, took), optional, None)?
                };
                args.push((input, if feature { format!("Some({arg})") } else { arg }));
            }
            Ok(listed(&instance.decl.inputs, args, if decl.formed.is_some() { among } else { pairs }))
        }
        /// A local holding the value writer function `f` of node instance `n` gives at the index,
        /// made by statements pushed onto `body`.
        fn value(&mut self, n: usize, f: usize, body: &mut String) -> Result<String, String> {
            buildable(self.plan, n, f, false, None)?;
            let instance = self.instance(n, "instance");
            if self.plan.instances[n].decl.functions[f].domain == Domain::Open {
                // Open functions, made once before the loop as the writer's own value: what it
                // calls made the same way, its calls compiled into the caller's.
                let mut made = String::new();
                let args = self.args(n, f, &mut made)?;
                self.pre.push_str(&made);
                let k = self.locals;
                self.locals += 1;
                let call = element(self.plan, n, f)?;
                let made = called(self.plan, n, f, &call, format!("&*{instance}"), "", args);
                // Giving the parts its type gives itself there, through its type's `given`.
                let made = match given(self.plan, n, f)? {
                    Some((given, bits)) => format!("{given}({made}, {bits})"),
                    None => made,
                };
                writeln!(self.pre, "    let a{k} = {made};").unwrap();
                return Ok(format!("a{k}"));
            }
            let args = self.args(n, f, body)?;
            let k = self.locals;
            self.locals += 1;
            let call = element(self.plan, n, f)?;
            let call = called(self.plan, n, f, &call, format!("&*{instance}"), "px, extent", args);
            // The value's type pinned by its slot's `at`: a generic element function (one
            // over the parts its type holds) is then called as the type held there.
            let slot = self.plan.instances[n].decl.functions[f].writes.iter().find_map(|w| match *w {
                Write::Output { port, how: Out::One } => Some(self.plan.instances[n].slots[port]),
                _ => None,
            });
            let value = match slot.and_then(|s| port_fn(self.plan, s, "at").ok()) {
                Some(at) => format!("typed({at}, {call})"),
                None => call,
            };
            // Fused, written in the form of its type as unfused.
            let value = slot.map_or(value.clone(), |s| formed(self.plan, n, s, &value));
            writeln!(body, "        let a{k} = {value};").unwrap();
            Ok(format!("a{k}"))
        }
    }
    buildable(plan, n, f, true, None)?;
    let instance = &plan.instances[n];
    let decl = &instance.decl.functions[f];
    let mut w = Gen { plan, binds: vec![], pre: String::new(), locals: 0, made: vec![] };
    let me = w.instance(n, if decl.writes_state() { "instance_mut" } else { "instance" });
    let me = if decl.writes_state() { format!("&mut *{me}") } else { format!("&*{me}") };
    let mut body = String::new();
    let args = w.args(n, f, &mut body)?;
    // Per output write: the sink it puts into (`oK`, the value returned into a list), handed to it,
    // and how its value is made after.
    let mut sinks: Vec<String> = vec![];
    let returned = decl.writes.iter().position(|x| matches!(x.output(), Some((_, Out::One))));
    // The loop over its domain and the index passed.
    let (index, looped): (&str, fn(&str) -> String) = match decl.domain {
        Domain::Grid(_) => ("px, extent", |body| {
            format!(
                "    for y in 0..extent[1] {{\n    for x in 0..extent[0] {{\n        let px = [x, y];\n        \
                 let i = y as usize * extent[0] as usize + x as usize;\n{body}    }}\n    }}\n"
            )
        }),
        Domain::Items { input } => {
            let slot = instance.bound[input].expect("checked by `buildable`");
            // Of the value as its code takes it: the local its argument is read from.
            let (held, took) = taken(instance, input);
            let len = named_fn(&plan.ports[slot].holding(took), "len")?;
            let optional = instance.decl.inputs[input].need != Need::Always;
            let get = if optional { "input_if" } else { "input" };
            let v = w.taken(slot, get, (held, took), optional, None)?;
            let got = if optional { ".expect(\"items this run\")" } else { "" };
            writeln!(w.pre, "    let count = {len}({v}{got}) as u32;").unwrap();
            let looped = |body: &str| format!("    for i in 0..count as usize {{\n{body}    }}\n");
            ("i as u32, count, extent", looped)
        }
        Domain::Once => {
            let looped = |body: &str| format!("    {{\n        let i = 0usize;\n{body}    }}\n");
            ("", looped)
        }
        Domain::Open => unreachable!("refused by `buildable`"),
    };
    let mut lists = String::new();
    // Said of the sinks before each call.
    let mut before = String::new();
    let mut after = String::new();
    // What is said of the sinks before any becomes a value.
    let mut counted = String::new();
    // The grids it states after its own (none but over a grid): each scatter's, in write order.
    let mut grids = matches!(decl.domain, Domain::Grid(_)) as usize;
    for (k, x) in decl.writes.iter().enumerate() {
        let Some((port, how)) = x.output() else { continue };
        let slot = instance.slots[port];
        let unread = matches!(x, Write::Unread { .. });
        let sink = match how {
            _ if Some(k) == returned => "Vec::new()".to_string(),
            Out::Scatter(combine) => {
                // One nothing reads is over no grid: what is put lands nowhere.
                let extent = if unread { "[0, 0]".to_string() } else { format!("g.extents[{grids}]") };
                grids += 1;
                let empty = port_fn(plan, slot, "empty")?;
                match combine {
                    Combine::Nearest => {
                        // Among equally near ones the lowest item's wins.
                        writeln!(before, "        o{k}.of_item(i as u32);").unwrap();
                        format!("::mr_core::Nearest::new({extent}, {empty}())")
                    }
                    Combine::Unique => format!("::mr_core::Unique::new({extent}, {empty}())"),
                    // By this API's code of the combine the element's type states.
                    Combine::Stated => format!("::{}::extension::combined({extent})", module_path!()),
                }
            }
            _ => "::mr_core::Emitted::default()".to_string(),
        };
        writeln!(lists, "    let mut o{k} = {sink};").unwrap();
        if Some(k) != returned {
            sinks.push(format!("&mut o{k}"));
        }
        if unread {
            // Nothing is made of it. Its sink stays, an argument of the code; what its elements are
            // is said by the type's own code, never run. Returned, its calls alone are counted.
            if Some(k) != returned {
                let collect = port_fn(plan, slot, "collect")?;
                writeln!(after, "    if false {{\n        let _ = {collect}(o{k}.into_values());\n    }}").unwrap();
            }
            continue;
        }
        w.binds.push(Bind::Output(slot));
        let b = w.binds.len() - 1;
        let value = match how {
            Out::One if decl.gives_finished() => format!("o{k}.pop().expect(\"called once\")"),
            // The one returned is in its form already.
            Out::One if Some(k) == returned => format!("{}(o{k})", port_fn(plan, slot, "collect")?),
            Out::One | Out::Emit | Out::Scatter(_) => {
                let collect = port_fn(plan, slot, "collect")?;
                if let (Out::One, Some(returned)) = (how, returned) {
                    let name = &instance.decl.outputs[port].name;
                    writeln!(counted, "    assert_eq!(o{k}.len(), o{returned}.len(), \"`{name}`: one value per call\");").unwrap();
                }
                if let Out::Scatter(Combine::Nearest) = how {
                    // Its keys, handed where the system asks for them.
                    w.binds.push(Bind::Keys(slot));
                    let kb = w.binds.len() - 1;
                    writeln!(after, "    if g.wants_keys({kb}) {{\n        g.put_keys({kb}, &o{k});\n    }}").unwrap();
                }
                match formed(plan, n, slot, "v") {
                    v if v == "v" => format!("{collect}(o{k}.into_values())"),
                    v => format!("{collect}(o{k}.into_values().into_iter().map(|v| {v}).collect())"),
                }
            }
            Out::Whole(_) | Out::Callable => unreachable!("refused by `buildable`"),
        };
        writeln!(after, "    let value = {value};\n    g.put({b}, value);").unwrap();
    }
    let call = element(plan, n, f)?;
    let value = if decl.asks_items() {
        // Its closure, asked once for all its items.
        writeln!(w.pre, "    let each = {};", called(plan, n, f, &call, me, "", args)).unwrap();
        format!("each({})", std::iter::once("i".to_string()).chain(sinks).collect::<Vec<_>>().join(", "))
    } else {
        called(plan, n, f, &call, me, index, args.into_iter().chain(sinks).collect())
    };
    let (value, keep) = match returned.map(|k| (k, decl.writes[k])) {
        // The value itself, as its stand-alone form writes it.
        Some((k, _)) if decl.gives_finished() => (value, format!("o{k}.push(value);")),
        Some((k, Write::Output { port, .. })) => (formed(plan, n, instance.slots[port], &value), format!("o{k}.push(value);")),
        Some((k, Write::Unread { port, .. })) => {
            let collect = port_fn(plan, instance.slots[port], "collect")?;
            (value, format!("if false {{\n            let _ = {collect}(vec![value]);\n        }}\n        o{k}.push(());"))
        }
        Some((_, Write::State)) | None => (value, "let () = value;".into()),
    };
    writeln!(body, "{before}        let value = {value};\n        {keep}").unwrap();
    let looped = looped(&body);
    // Its nodes taken first: asked only whether their objects are of the types its code takes
    // (`Group::probing`), it returns then.
    let (instances, rest): (Vec<&str>, Vec<&str>) =
        w.pre.lines().partition(|l| l.contains(" = g.instance(") || l.contains(" = g.instance_mut("));
    let pre = format!(
        "{}    if g.probing() {{\n        return;\n    }}\n{}",
        instances.iter().map(|l| format!("{l}\n")).collect::<String>(),
        rest.iter().map(|l| format!("{l}\n")).collect::<String>()
    );
    let text = format!(
        "// Built for `{}`.\n{HELPERS}#[unsafe(no_mangle)]\n#[allow(unused_variables, clippy::all)]\npub fn mr_built(g: &mut ::mr_core::Group) {{\n    \
         let extent = g.extent;\n{pre}{lists}{looped}{counted}{after}}}\n",
        plan.name(n, f),
    );
    Ok((text, w.binds))
}

/// The code of `e`, a value node instance `n` writes to slot `slot`, in the form of the slot's type
/// where it states one ([`mr_core::Element::FORM`]): this API's extension's code of it
/// ([`extension::formed`]), the form's knobs reaching `n` as constants.
fn formed(plan: &Plan, n: usize, slot: usize, e: &str) -> String {
    let Some(form) = plan.ports[slot].stored.and_then(|s| s.form) else { return e.to_string() };
    let at = extension::FORMS.iter().position(|f| f.0 == form.name).expect("refused when the node instance was made");
    let knobs: Vec<String> = form.values(&plan.instances[n].knobs).iter().map(|v| format!("{v:?}f64")).collect();
    format!("::{}::extension::formed({e}, {at}, &[{}])", module_path!(), knobs.join(", "))
}

/// What every build may call: `typed` gives `e`, its type the element `at` gives (what a fused
/// writer's value is pinned by); `absent` gives no value, of the dynamic code `open` gives.
const HELPERS: &str = "#[allow(dead_code)]\n#[inline(always)]\nfn typed<V: ?Sized, E>(_: for<'a> fn(&'a V, usize) -> &'a E, e: E) -> E {\n    e\n}\n\
    #[allow(dead_code)]\n#[inline(always)]\nfn absent<'a, V: ?Sized, D: ?Sized>(_: fn(&'a V) -> &'a D) -> Option<&'a D> {\n    None\n}\n";

/// What a build is made with: rustc, the core and parts libraries this process runs, and
/// the directories holding the crates those were built with; and what keys its builds.
struct Toolchain {
    rustc: &'static Path,
    core: Running,
    parts: Running,
    deps: Vec<PathBuf>,
    /// A hash of everything a build depends on besides its source: rustc's version (`-vV`),
    /// the contents of the core and parts libraries this process runs, and their paths.
    key: u64,
}

/// The directories holding the crates the library at `lib` was built with, in the cargo target
/// directory (`target/<profile>`) it lies in, at its top or in its own unit's: `deps/`, and each
/// unit's `build/<crate>/<hash>/out/`. Stale crates there do no harm: rustc picks each by the
/// hash its user recorded.
fn crate_dirs(lib: &Path) -> Vec<PathBuf> {
    let beside = lib.parent().expect("a file");
    let profile = beside.ancestors().find(|d| d.join("build").is_dir()).unwrap_or(beside);
    let read = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
    let mut dirs = vec![profile.to_path_buf(), profile.join("deps")];
    for unit in read(&profile.join("build")).iter().flat_map(|c| read(c)) {
        dirs.push(unit.join("out"));
    }
    dirs.retain(|d| {
        read(d).iter().any(|f| f.extension().is_some_and(|x| x == "rlib" || x == "rmeta" || x == DLL_EXTENSION))
    });
    dirs
}

/// The directory builds against the library of parts at `parts` are cached under.
fn builds_root(parts: &Path) -> PathBuf {
    parts.parent().expect("a file").join("mr-builds")
}

fn toolchain() -> Result<&'static Toolchain, String> {
    static T: OnceLock<Result<Toolchain, String>> = OnceLock::new();
    T.get_or_init(|| {
        let rustc = rustc();
        let (core, parts) = (running("mr_core")?, running("mr_parts")?);
        let version = std::process::Command::new(rustc)
            .arg("-vV")
            .output()
            .map_err(|e| unstarted(rustc, &e))?;
        let mut h = DefaultHasher::new();
        version.stdout.hash(&mut h);
        for lib in [&core, &parts] {
            lib.unchanged()?;
            lib.path.hash(&mut h);
            std::fs::read(&lib.path).map_err(|e| format!("{}: {e}", lib.path.display()))?.hash(&mut h);
            // Replaced while it was read: the contents hashed may not be the ones loaded.
            lib.unchanged()?;
        }
        let deps = crate_dirs(&parts.path);
        Ok(Toolchain { rustc, core, parts, deps, key: h.finish() })
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// A library besides the core's and that of parts that the source of a build names, and the hash of its
/// path and contents.
struct Linked {
    name: String,
    lib: Running,
    key: u64,
}

/// The crates the source `text` names, each once: what a path in it begins with.
fn crates_named(text: &str) -> Vec<&str> {
    let mut named: Vec<&str> = vec![];
    for (at, _) in text.match_indices("::") {
        let before = &text[..at];
        let name = &before[before.rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(0, |k| k + 1)..];
        // Not one within a path; one `::` stands before begins a path all the same.
        let rest = before[..before.len() - name.len()].strip_suffix("::");
        let within = rest.is_some_and(|r| r.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '>'));
        if !name.is_empty() && !within && !named.contains(&name) {
            named.push(name);
        }
    }
    named
}

/// The libraries besides the core's and that of parts whose code the source `text` calls: those of the
/// crates it names that this process runs.
fn linked(text: &str) -> Result<Vec<Arc<Linked>>, String> {
    static FOUND: Mutex<Vec<Arc<Linked>>> = Mutex::new(vec![]);
    let mut found = FOUND.lock().unwrap();
    let mut all = vec![];
    for name in crates_named(text).into_iter().filter(|n| !["mr_core", "mr_parts"].contains(n)) {
        if let Some(known) = found.iter().find(|l| l.name == name) {
            all.push(known.clone());
        } else if let Ok(lib) = running(name) {
            lib.unchanged()?;
            let mut h = DefaultHasher::new();
            lib.path.hash(&mut h);
            std::fs::read(&lib.path).map_err(|e| format!("{}: {e}", lib.path.display()))?.hash(&mut h);
            lib.unchanged()?;
            found.push(Arc::new(Linked { name: name.into(), lib, key: h.finish() }));
            all.extend(found.last().cloned());
        }
    }
    Ok(all)
}

/// Has the compiler `cmd` runs find the crates of `t` and `linked`, and what they were built with.
fn finding(cmd: &mut std::process::Command, t: &Toolchain, linked: &[Arc<Linked>]) {
    for d in &t.deps {
        cmd.arg("-L").arg(format!("dependency={}", d.display()));
    }
    let own = [("mr_core", &t.core), ("mr_parts", &t.parts)];
    for (name, lib) in own.into_iter().chain(linked.iter().map(|l| (l.name.as_str(), &l.lib))) {
        cmd.arg("--extern").arg(format!("{name}={}", lib.path.display()));
    }
}

/// What a build for this machine is made for, as `rustc` says: the processor it takes
/// `native` for and the target features that gives. Part of such a build's key, so a cache
/// carried to another machine is not used there.
fn machine(rustc: &Path) -> Result<&'static [u8], String> {
    static M: OnceLock<Result<Vec<u8>, String>> = OnceLock::new();
    M.get_or_init(|| {
        let out = std::process::Command::new(rustc)
            .args(["-C", "target-cpu=native", "--print", "cfg", "--print", "target-cpus"])
            .output()
            .map_err(|e| unstarted(rustc, &e))?;
        match out.status.success() {
            true => Ok(out.stdout),
            false => Err(format!("rustc cannot tell this machine: {}", String::from_utf8_lossy(&out.stderr))),
        }
    })
    .as_deref()
    .map_err(Clone::clone)
}

/// The builds this process has loaded, by key, each with its file in the cache.
static LOADED: Mutex<Option<HashMap<u64, (Entry, PathBuf)>>> = Mutex::new(None);

/// The builds kept under the directory `root`, in directories of it, one per toolchain key; the
/// file beside each says what it is of.
fn builds(root: PathBuf) -> Files {
    let of = |lib: &Path| std::fs::read_to_string(of_file(lib)).unwrap_or_else(|_| "not recorded".into());
    Files { at: root, prefix: "mr_built_", ending: DLL_EXTENSION, of }
}

/// The builds kept next to this process's library of parts.
fn kept() -> Result<Files, String> {
    Ok(builds(builds_root(&running("mr_parts")?.path)))
}

/// Removes the build of `key`, unless this process has loaded it.
fn remove(key: &str) -> Result<(), String> {
    // Held while removing, so the file is not loaded meanwhile.
    let loaded = LOADED.lock().unwrap();
    kept()?.remove(key, |lib| loaded.iter().flatten().any(|(_, (_, l))| l == lib))
}

/// How a build was found or made, for its cost as shown.
#[derive(Clone)]
enum Origin {
    /// Already loaded in this process (from this file).
    Loaded(PathBuf),
    /// Loaded from the cache on disk.
    Disk(PathBuf),
    /// Compiled now (`.1`: why the file cached under its key was not used, if one was there).
    Compiled(PathBuf, Option<String>),
}

/// The name of the symbol a build exports its key under, checked when it is loaded.
const KEY_SYMBOL: &[u8] = b"mr_built_key";

/// Loads the build at `lib`, if it exports `key`: its entry, good while the library given with it
/// is not dropped.
fn load(lib: &Path, key: u64) -> Result<(Entry, libloading::Library), String> {
    // SAFETY: a library in the builds directory is made by this module (from a source it
    // wrote, against the very libraries loaded here: the key covers both, and is checked
    // before anything else is used); it exports `mr_built_key: u64` and `mr_built` of type
    // `Entry`, and is unloaded only where the entry given is not used.
    unsafe {
        let l = libloading::Library::new(lib).map_err(|e| format!("loading {}: {e}", lib.display()))?;
        let found: *const u64 = *l.get::<*const u64>(KEY_SYMBOL).map_err(|e| format!("{}: {e}", lib.display()))?;
        if *found != key {
            return Err(format!("{} holds the build of key {:016x}, not {key:016x}", lib.display(), *found));
        }
        let e: Entry = *l.get::<Entry>(b"mr_built").map_err(|e| format!("{}: {e}", lib.display()))?;
        Ok((e, l))
    }
}

/// Builds `text`, for this machine or for any of its architecture (or finds it built), and
/// loads it. Builds are cached on disk under a key covering the source and everything else
/// they depend on ([`Toolchain::key`], and [`machine`] for a build for this one); the key is
/// built into the library and checked when it is loaded, so a cached file that is not the
/// build asked for (another key under its name, a broken file) is never used: it is
/// compiled again in its place. A compiled one is recorded as being of `of`, and all APIs'
/// kept builds (`caches`) are then trimmed to the limit.
fn build_and_load(text: &str, for_machine: bool, of: &str, caches: &[Cache]) -> Result<(Entry, Origin), String> {
    mr_core::tally::time("scalar.build", Some(mr_core::tally::key(text)), || build_and_load_untallied(text, for_machine, of, caches))
}

fn build_and_load_untallied(text: &str, for_machine: bool, of: &str, caches: &[Cache]) -> Result<(Entry, Origin), String> {
    let t = toolchain()?;
    let linked = linked(text)?;
    let mut h = DefaultHasher::new();
    t.key.hash(&mut h);
    linked.iter().for_each(|l| l.key.hash(&mut h));
    text.hash(&mut h);
    for_machine.hash(&mut h);
    if for_machine {
        machine(t.rustc)?.hash(&mut h);
    }
    let key = h.finish();
    if let Some((e, lib)) = LOADED.lock().unwrap().get_or_insert_default().get(&key) {
        touch(lib);
        return Ok((*e, Origin::Loaded(lib.clone())));
    }
    t.core.unchanged()?;
    t.parts.unchanged()?;
    linked.iter().try_for_each(|l| l.lib.unchanged())?;
    let root = builds_root(&t.parts.path);
    let dir = root.join(format!("{:016x}", t.key));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    static PRUNED: std::sync::Once = std::sync::Once::new();
    PRUNED.call_once(|| prune(&root, &dir));
    let lib = dir.join(builds(root.clone()).name(&format!("{key:016x}")));
    let why = {
        // Held from loading to recording it, so no build added meanwhile removes the file.
        let mut loaded = LOADED.lock().unwrap();
        match lib.is_file().then(|| load(&lib, key)) {
            Some(Ok((entry, l))) => {
                std::mem::forget(l);
                loaded.get_or_insert_default().insert(key, (entry, lib.clone()));
                touch(&lib);
                return Ok((entry, Origin::Disk(lib)));
            }
            not => not.and_then(Result::err),
        }
    };
    let limit = kept_limit(BUILDS_LIMIT)?;
    let made = mr_core::tally::time("scalar.rustc", Some(key), || compile(t, &linked, text, for_machine, &lib, key))?;
    let entry = {
        let mut loaded = LOADED.lock().unwrap();
        // Loaded before it takes its place, so a build in the cache is one that loads.
        let (entry, l) = load(&made, key)
            .and_then(|(entry, l)| {
                // Only for the listing: one that cannot be written is shown as not recorded.
                let _ = std::fs::write(of_file(&lib), of);
                match place(&made, &lib) {
                    Ok(()) => Ok((entry, l)),
                    // Not every system puts a file in the place of one that is loaded: another
                    // process built the same meanwhile and runs it, so this one does too.
                    Err(e) => {
                        drop(l);
                        let _ = std::fs::remove_file(&made);
                        load(&lib, key).map_err(|_| e)
                    }
                }
            })
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&made);
            })?;
        std::mem::forget(l);
        loaded.get_or_insert_default().insert(key, (entry, lib.clone()));
        entry
    };
    // With the lock released: removing a build takes it.
    trim_kept(caches, limit);
    Ok((entry, Origin::Compiled(lib, why)))
}

/// Removes from the cache `root` everything but `kept`, the builds of this process's
/// libraries: a build against other libraries can be loaded by no process that may still
/// build (the libraries on disk are this process's, checked before every build), so the
/// cache holds only what can be used. A file that cannot be removed stays.
fn prune(root: &Path, kept: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path != kept {
            let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        }
    }
}

/// Compiles `text` into a library exporting `key`, and returns it: a file of its own beside
/// `lib`, to be renamed into place there when done, so builds running at once never see each other's
/// halves. The libraries it is built against are looked at again once the compiler is done: of one
/// replaced meanwhile it may have read either file, so what it made is not used.
fn compile(t: &Toolchain, linked: &[Arc<Linked>], text: &str, for_machine: bool, lib: &Path, key: u64) -> Result<PathBuf, String> {
    let tmp = beside(lib);
    let src = tmp.with_extension("rs");
    let full = format!("{text}\n#[unsafe(no_mangle)]\npub static mr_built_key: u64 = 0x{key:016x};\n");
    std::fs::write(&src, &full).map_err(|e| format!("{}: {e}", src.display()))?;
    let mut cmd = std::process::Command::new(t.rustc);
    cmd.args(["--edition", "2024", "--crate-type", "cdylib", "--crate-name", "mr_built", "-C", "opt-level=3"])
        .args(["-C", "prefer-dynamic", "-C", "debuginfo=0", "-A", "non_upper_case_globals"]);
    if for_machine {
        cmd.args(["-C", "target-cpu=native"]);
    }
    finding(&mut cmd, t, linked);
    cmd.arg("-o")
        .arg(&tmp)
        .arg(&src);
    let out = cmd.output().map_err(|e| unstarted(t.rustc, &e))?;
    // The source, and what a linker writes beside the library to link others against it.
    let made = tmp.file_stem().expect("a file");
    for entry in std::fs::read_dir(tmp.parent().expect("a file")).into_iter().flatten().flatten() {
        let path = entry.path();
        if path != tmp && Path::new(&entry.file_name()).file_prefix() == Some(made) {
            let _ = std::fs::remove_file(&path);
        }
    }
    let unchanged = [&t.core, &t.parts].into_iter().chain(linked.iter().map(|l| &l.lib)).try_for_each(Running::unchanged);
    if unchanged.is_err() || !out.status.success() {
        let _ = std::fs::remove_file(&tmp);
    }
    unchanged?;
    if !out.status.success() {
        let all = String::from_utf8_lossy(&out.stderr);
        let mut wrong = match all.trim() {
            "" => format!("it said nothing ({})", out.status),
            _ => errors(&all),
        };
        if let Some((end, _)) = wrong.char_indices().nth(SAID) {
            let whole = lib.with_extension("said");
            let place = match std::fs::write(&whole, &out.stderr) {
                Ok(()) => whole.display().to_string(),
                Err(e) => format!("not kept, {}: {e}", whole.display()),
            };
            wrong.truncate(end);
            wrong.push_str(&format!("\n… cut here, all of it: {place}"));
        }
        return Err(format!("rustc failed on the build: {wrong}\n--- source ---\n{text}"));
    }
    Ok(tmp)
}

/// How many characters of what a failed build says is wrong are told; where there are more, all
/// that was said is kept beside the build's place, in a file ending in `said`.
const SAID: usize = 6000;

/// The errors in `said`, what `rustc` wrote: each with what stands under it, the linker's own words
/// among them, but not the linker's command line; no warning, and not the count of them all. All of
/// it where nothing in it is known as an error.
fn errors(said: &str) -> String {
    let (mut kept, mut within, mut command) = (vec![], false, false);
    for line in said.lines() {
        // What is under a message is indented, or begins with the number of a line of source.
        let begins = |word: &str| line.strip_prefix(word).is_some_and(|l| l.starts_with([':', '[']));
        if begins("error") || begins("warning") {
            within = begins("error") && !line.starts_with("error: aborting due to");
            command = line.starts_with("error: linking with ");
        }
        let note = line.trim_start().strip_prefix("= note:").map(str::trim_start);
        // The first note under it is the command, its words quoted; the next may say it is cut.
        let of_command = command && note.is_some_and(|n| n.contains("\" \"") || n.starts_with("some arguments are omitted"));
        command &= of_command || note.is_none();
        if within && !of_command {
            kept.push(line);
        }
    }
    let kept = kept.join("\n");
    if kept.is_empty() { said.trim().into() } else { kept.trim_end().into() }
}

impl Backend for Scalar {
    fn call(&self, instance: &mut dyn DynInstance, f: usize, io: &mut Io) {
        instance.call(f, io);
    }
    fn source(&self, plan: &Plan, n: usize, f: usize) -> Option<String> {
        source(plan, n, f).ok().map(|(src, _)| src)
    }
    fn sources_of(&self, plan: &Plan, instance: &str) -> (Named, Named) {
        sources_of(plan, instance)
    }
    fn type_checked(&self, units: &[(String, String)]) -> Named {
        type_checked(units)
    }
    fn can_fuse(&self, plan: &Plan, (n, f): (usize, usize), (p, g): (usize, usize)) -> Result<(), String> {
        // The slot the reader reads in place: the one the writer writes.
        let shared = plan.instances[p].decl.functions[g].writes.iter().find_map(|w| match *w {
            Write::Output { port, .. } => Some(plan.instances[p].slots[port]),
            Write::Unread { .. } | Write::State => None,
        });
        // A reader giving open functions is itself computed in place, inside its callers.
        let reader = plan.instances[n].decl.functions[f].domain != Domain::Open;
        buildable(plan, n, f, reader, shared)?;
        buildable(plan, p, g, false, None)
    }
    fn build(&self, plan: &Plan, n: usize, f: usize) -> Result<(Built, Vec<Bind>), Invalid> {
        let fail = |reason: String| Invalid::new(Why::Build, plan.name(n, f), reason);
        let (text, binds) = source(plan, n, f).map_err(fail)?;
        let (entry, origin) =
            build_and_load(&text, plan.for_machine, &described(plan, n, f), &plan.caches).map_err(|why| fail(failed(plan, n, f, why)))?;
        Ok((Box::new(Loaded(entry, origin)), binds))
    }
    fn build_note(&self, built: &Built) -> String {
        let Loaded(_, origin) = built.downcast_ref().expect("built by this back end");
        match origin {
            Origin::Loaded(_) => "already loaded in this process".into(),
            Origin::Disk(lib) => format!("loaded from the cache ({})", lib.display()),
            Origin::Compiled(lib, None) => format!("compiled by rustc ({})", lib.display()),
            Origin::Compiled(lib, Some(why)) => {
                format!("compiled by rustc ({}), the file cached under its key unusable: {why}", lib.display())
            }
        }
    }
    fn build_size(&self, built: &Built) -> Option<u64> {
        let Loaded(_, origin) = built.downcast_ref().expect("built by this back end");
        let (Origin::Loaded(lib) | Origin::Disk(lib) | Origin::Compiled(lib, _)) = origin;
        std::fs::metadata(lib).ok().map(|m| m.len())
    }
    fn bakes_knobs(&self, _: &Plan, _: usize) -> bool {
        // Knobs live in the node objects the build is called with.
        false
    }
    fn call_built(&self, built: &Built, group: &mut Group) {
        let Loaded(entry, _) = built.downcast_ref().expect("built by this back end");
        entry(group);
    }
}

/// It makes no pictures: it draws by no device.
pub fn painting() -> Option<crate::paint::Painting> {
    None
}

pub fn api() -> ApiDecl {
    ApiDecl {
        facts: ApiFacts {
            native: true,
            shader: false,
            // Functions with fused reads are built together (module doc); the rest are called
            // as each node's own Rust object.
            fuses: true,
            // A value landing on an index another holds at the same distance loses: the first
            // to land wins (the node's own code and the built loop alike), in shares too the first
            // of the whole set.
            ties: &[Tie { combine: Combine::Nearest, case: "hits_at_one_distance", mode: "first_listed" }],
            // Each function runs once per call, whatever it scatters.
            repeats: &[],
            // A band is its node's own code over the band's calls, a loop of any length.
            band: u32::MAX,
        },
        reaches: || {
            vec![Reach {
                device: "cpu",
                host: true,
            }]
        },
        open: mr_core::opener(|_| Ok(Box::new(Scalar))),
        cache: Cache::Kept { list: || Ok(kept()?.list()), remove, clear: || kept()?.clear() },
        forms: extension::FORMS,
        combines: extension::COMBINES,
        misfit: None,
    }
}

use mr_core::backend::Named;

/// The sources of the build of every scalar function of node instance `instance` of `plan`, as
/// named
/// `INSTANCE.FUNCTION`, for [`type_checked`], and each function that has none with why: an open
/// function is computed only inside its callers' builds, a refused one says why.
fn sources_of(plan: &Plan, instance: &str) -> (Named, Named) {
    let (mut made, mut left) = (vec![], vec![]);
    let Some(n) = plan.instances.iter().position(|p| p.id == instance) else { return (made, left) };
    for f in 0..plan.instances[n].decl.functions.len() {
        if plan.instances[n].decl.code("scalar").is_none() {
            continue;
        }
        let name = plan.name(n, f);
        if plan.instances[n].decl.functions[f].domain == Domain::Open {
            left.push((name, "open: built only inside its callers".into()));
            continue;
        }
        // As the declaration check says: built are functions over a grid and those calling
        // open functions; any other runs by its node's object.
        let decl = &plan.instances[n].decl.functions[f];
        let calls = decl.reads.iter().any(|r| matches!(r, Read::Input { how: Access::Calls, .. }));
        if !calls && !matches!(decl.domain, Domain::Grid(_)) {
            left.push((name, "never built: not over a grid and calling no open function".into()));
            continue;
        }
        match source(plan, n, f) {
            Ok((text, _)) => made.push((name, text)),
            Err(why) => left.push((name, why)),
        }
    }
    (made, left)
}

/// Type checks (no code made, nothing run) the builds `units` (a name and the source of
/// [`sources_of`] each) as one crate, one module each, with rustc: the name and the messages of
/// each unit that does not check.
fn type_checked(units: &[(String, String)]) -> Vec<(String, String)> {
    let t = match toolchain() {
        Ok(t) => t,
        Err(e) => return vec![("toolchain".into(), e)],
    };
    let mut text = String::new();
    let mut at = vec![];
    for (k, (_, source)) in units.iter().enumerate() {
        text.push_str(&format!("mod m{k} {{\n"));
        at.push(text.lines().count() + 1);
        text.push_str(&source.replace("#[unsafe(no_mangle)]\n", ""));
        text.push_str("}\n");
    }
    let linked = match linked(&text) {
        Ok(linked) => linked,
        Err(e) => return vec![("toolchain".into(), e)],
    };
    // Its own place per call: calls run at once (tests of one process) must not share a file.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mr_checked_{}_{call}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let src = dir.join("checked.rs");
    if let Err(e) = std::fs::write(&src, &text) {
        return vec![("crate".into(), e.to_string())];
    }
    let mut cmd = std::process::Command::new(t.rustc);
    cmd.args(["--edition", "2024", "--crate-type", "lib", "--crate-name", "mr_checked", "--emit=metadata"])
        .args(["-A", "non_upper_case_globals", "-A", "warnings", "--error-format=short"]);
    finding(&mut cmd, t, &linked);
    cmd.arg("--out-dir")
        .arg(&dir)
        .arg(&src);
    let out = cmd.output();
    let _ = std::fs::remove_dir_all(&dir);
    let out = match out {
        Ok(o) => o,
        Err(e) => return vec![("toolchain".into(), unstarted(t.rustc, &e))],
    };
    if out.status.success() {
        return vec![];
    }
    let mut found: Vec<(String, String)> = vec![];
    let stderr = String::from_utf8_lossy(&out.stderr);
    for line in stderr.lines().filter(|l| l.contains("checked.rs:")) {
        // Short form: `PATH:LINE:COL: error[..]: message`.
        let line_of = line.split_once("checked.rs:").and_then(|(_, r)| r.split(':').next()?.parse::<usize>().ok());
        let name = match line_of.and_then(|l| at.iter().rposition(|&a| a <= l)) {
            Some(k) => units[k].0.clone(),
            None => "crate".into(),
        };
        match found.iter_mut().find(|(n, _)| *n == name) {
            Some((_, m)) => m.push_str(&format!("\n{line}")),
            None => found.push((name, line.to_string())),
        }
    }
    if found.is_empty() {
        found.push(("crate".into(), stderr.lines().take(10).collect::<Vec<_>>().join("\n")));
    }
    found
}
