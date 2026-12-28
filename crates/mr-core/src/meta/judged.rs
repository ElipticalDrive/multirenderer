//! Why a node cannot be judged as it states ([`super::refusal`]), and what says so: which references
//! judge it, by which cases, over which inputs.
use super::Made;
use crate::{Domain, Library, Meaning, Mode, Need, Node, Out, Write};

/// The port of `to` that pairs with port `p` of a node of the same node type: the one of its
/// role, a list with a list, if `to` has it.
pub(crate) fn pairing(p: &crate::Port, to: &[crate::Port]) -> Option<usize> {
    to.iter().position(|q| q.name == p.name && q.list == p.list && q.truth_of.is_none())
}

/// The edge type of `p`, in words.
pub(crate) fn carried(p: &crate::Port) -> String {
    format!("{}{}", if p.list { "a list of " } else { "" }, p.category_name())
}

/// Why `c` cannot be compared with `r`, a reference of its node type, by the inputs `r` requires, in
/// words following the name of `r`: the first of them (of a group of alternatives, all) that `c`
/// lacks, having none of the role, or a list where `r` takes one value or the reverse. Fed to `r` alone, it would be judged by other work.
pub(crate) fn lacked(c: &Node, r: &Node) -> Option<String> {
    let has = |p: &crate::Port| pairing(p, &c.inputs).is_some();
    let lacks = |p: &&crate::Port| match p.need {
        Need::Always => !has(p),
        Need::Optional => false,
        Need::OneOf(_) => !r.inputs.iter().any(|q| q.need == p.need && has(q)),
    };
    let p = r.inputs.iter().find(lacks)?;
    let own = c.inputs.iter().find(|q| q.name == p.name);
    let own = own.map_or("has none of that role".into(), |q| format!("has one of `{}` there", carried(q)));
    Some(format!("which requires the input `{}` (`{}`), where the node {own}", p.name, carried(p)))
}

/// The iterated edges `c`'s type lets it close on itself, as (output, input) pairs: an output one
/// of its functions writes as emitted items, bound back to an input of the same carried type
/// that one of its functions runs over as items and that states what it starts as (the k-th such
/// output with the k-th such input of its type). Declared facts alone decide it; a check runs the
/// node with each closed, what the input starts as fed in its stead, to the end of the rounds:
/// such an output is the node's own choice of each round's work and is not compared, its other
/// outputs are compared as the rounds leave them.
pub(crate) fn iterations(c: &Node) -> Vec<(usize, usize)> {
    let emitted = |o: usize| c.functions.iter().any(|f| f.writes.iter().any(|w| matches!(w, Write::Output { port, how: Out::Work } if *port == o)));
    let over = |i: usize| c.inputs[i].starts_as.is_some() && c.functions.iter().any(|f| f.domain == Domain::Items { input: i });
    let mut used = vec![];
    let mut pairs = vec![];
    for o in (0..c.outputs.len()).filter(|&o| emitted(o)) {
        if let Some(i) = (0..c.inputs.len()).find(|&i| c.inputs[i].typed() == c.outputs[o].typed() && over(i) && !used.contains(&i)) {
            used.push(i);
            pairs.push((o, i));
        }
    }
    pairs
}

/// The references of `c`, a group per judge: each group gives one reference a check of `c` is
/// judged by ([`crate::scoring::policies`]). A source: a group per node type its type declares
/// ([`crate::NodeType::checked_by`]); any other: the one it names, or itself, a reference.
pub(crate) fn judges(made: &Made, c: &Node) -> Vec<Vec<&'static str>> {
    if c.inputs.is_empty() {
        return made.type_at(c).map_or(vec![], |t| super::checks(made, made.types[t].0, &made.types[t].1).0);
    }
    let named = c.tested.or(c.listed).and_then(|n| made.part(n));
    let ours = named.filter(|p| p.meaning == Some(Meaning::Reference) && super::same_type(&p.node, c));
    ours.map(|p| vec![p.name]).into_iter().collect()
}

/// The corner cases `c` keeps when it runs on `api` (case, mode): those it states for every API
/// or for that one, and for each combine it scatters through there the tie that API states
/// ([`crate::Tie`]) unless it states that case itself. `None`: what it states for every API.
pub fn stated(lib: &Library, c: &Node, api: Option<&str>) -> Vec<(&'static str, &'static str)> {
    let mut out: Vec<(&'static str, &'static str)> = c.cases.keeps.iter().filter(|k| k.apis.is_empty() || api.is_some_and(|a| k.apis.contains(&a))).map(|k| (k.case, k.mode)).collect();
    let Some((api, decl)) = api.and_then(|a| lib.apis().iter().find(|(n, _)| *n == a)) else { return out };
    for f in c.functions.iter().filter(|f| f.apis.contains(api)) {
        for w in &f.writes {
            let Write::Output { how: Out::Scatter(combine, _), .. } = w else { continue };
            for t in decl.facts.ties.iter().filter(|t| t.combine == *combine) {
                if !out.iter().any(|(k, _)| *k == t.case) {
                    out.push((t.case, t.mode));
                }
            }
        }
    }
    out
}

/// How reference `r` covers case `case`, if it does.
pub(crate) fn covering(r: &Node, case: &str) -> Option<crate::Covers> {
    r.cases.covers.iter().find(|d| d.case.name == case).copied()
}

/// How reference `r` covers case `case` and the mode of its knob giving the answer `mode`, if it does.
pub(crate) fn decided(r: &Node, case: &str, mode: &str) -> Option<(crate::Covers, Mode)> {
    let decl = covering(r, case)?;
    let knob = r.knobs.iter().find(|k| k.name == decl.knob)?;
    if let Some(any) = decl.case.any.filter(|a| a.name == mode) {
        return Some((decl, any));
    }
    knob.modes.iter().find(|m| m.name == mode).map(|m| (decl, *m))
}

/// How many of the cases `kept` each of the references `among` decides.
pub(crate) fn deciding(made: &Made, kept: &[(&'static str, &'static str)], among: &[&'static str]) -> Vec<usize> {
    let decides = |r: &Node| kept.iter().filter(|(k, m)| decided(r, k, m).is_some()).count();
    among.iter().map(|name| decides(&made.part(name).expect("listed").node)).collect()
}

/// Why nothing says which reference judges node `name` (`c`), if so: two of one type decide
/// equally many of the cases it keeps where it runs, and none decides more ([`crate::scoring::policy`]).
pub(crate) fn tied(lib: &Library, name: &str, c: &Node) -> Option<String> {
    let made = lib.made();
    let mut apis: Vec<&'static str> = c.functions.iter().flat_map(|f| f.apis.iter().copied()).collect();
    apis.sort();
    apis.dedup();
    judges(&made, c).iter().filter(|g| g.len() > 1).find_map(|among| {
        std::iter::once(None).chain(apis.iter().map(|a| Some(*a))).find_map(|api| {
            let counts = deciding(&made, &stated(lib, c, api), among);
            let most = counts.iter().max()?;
            let mut best = among.iter().zip(&counts).filter(|(_, n)| *n == most).map(|(r, _)| r);
            let (a, b) = (best.next()?, best.next()?);
            Some(format!("node `{name}`: references `{a}` and `{b}` each decide {most} of the cases it keeps: nothing says which judges it"))
        })
    })
}

/// [`crate::scoring`]'s `before` by the types `made` holds.
pub(crate) fn before_in(made: &Made, c: &Node) -> Vec<(usize, usize)> {
    let Some(t) = made.type_at(c) else { return vec![] };
    let at = |name: &str| c.inputs.iter().position(|i| i.name == name);
    c.before(&made.types[t].1).filter_map(|(then, now)| Some((at(then)?, at(now)?))).collect()
}

/// Whether knob `k` of `c` is one of numbers its checks try at the ends of its range: without
/// modes, covering no corner case, not the rank ([`crate::Cases::rank`]), whose every value the
/// check tries where a case is free, nor of a strategy, which changes no result.
pub(crate) fn tried_at_its_ends(c: &Node, k: &crate::KnobDecl) -> bool {
    let of_cases = c.cases.covers.iter().map(|d| d.knob).chain(c.cases.rank.map(|r| r.knob));
    k.modes.is_empty() && !of_cases.into_iter().any(|n| n == k.name) && !crate::strategy::is_of(c, k.name)
}

/// The most runs a node states it needs to settle: eight ranges.
pub const MOST: u32 = 128;

/// The inputs of `c`, which settles, that are its own output of the run before, each with that
/// output, by index. Which they are its ports say: an input stating what it holds where no run
/// came before ([`crate::Port::starts_as`](field@crate::Port::starts_as)) is of a run before,
/// and unless it is stated to be another input's ([`Node::before`](fn@Node::before)) or it is
/// fed from round to round ([`iterations`]), of a node that builds up its result it is that
/// result: its one output of the input's type. An error where that is not one.
pub(crate) fn own_earlier(made: &Made, c: &Node) -> Result<Vec<(usize, usize)>, String> {
    let (rounds, before) = (iterations(c), before_in(made, c));
    let earlier = |i: &usize| c.inputs[*i].starts_as.is_some() && !rounds.iter().any(|r| r.1 == *i) && !before.iter().any(|b| b.0 == *i);
    let mut own = vec![];
    for i in (0..c.inputs.len()).filter(earlier) {
        let input = &c.inputs[i];
        let gives = |o: &usize| c.outputs[*o].typed() == input.typed() && c.outputs[*o].truth_of.is_none() && !rounds.iter().any(|r| r.0 == *o);
        let outputs: Vec<usize> = (0..c.outputs.len()).filter(gives).collect();
        let [o] = outputs[..] else {
            return Err(format!("its input `{}` is of the run before, and {} of its outputs are of that type: which it is cannot be told", input.name, outputs.len()));
        };
        own.push((i, o));
    }
    Ok(own)
}

/// Why node `name` (`c`) cannot be measured settling as it states, if so.
pub(crate) fn misfit(made: &Made, name: &str, c: &Node) -> Option<String> {
    let runs = c.settles?;
    let why = match own_earlier(made, c) {
        _ if !runs.is_power_of_two() || runs > MOST => format!("the runs are a power of two up to {MOST}"),
        Err(why) => why,
        Ok(_) => return None,
    };
    Some(format!("node `{name}` states that it settles within {runs} runs: {why}"))
}

/// Why the cases node `name` (`c`) states of its own are refused, if they are.
pub(crate) fn own_misfit(lib: &Library, name: &str, c: &Node) -> Option<String> {
    c.cases.own.iter().find_map(|o| o.refused(lib, c).map(|why| format!("node `{name}` states cases of its own for `{}`: {why}", o.input)))
}
