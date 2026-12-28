//! A pipeline written as the Rust program building it.
use std::{collections::{BTreeMap, BTreeSet}, fmt::Write};

use super::{RENDERER, generic, named_well};
use crate::{
    BuiltPipeline, UnitSpec,
    pipeline::{End, INPUT_PORT, TOLD_PORT},
};

/// Words no variable is named by, and the pipeline's own name in the pipeline's code.
const RESERVED: &[&str] = &[
    "s", "_", "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for",
    "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static",
    "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final",
    "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try",
];

/// A variable for the object named `name`: its name in lower case, what no variable holds as
/// `_`, a number after it where it is taken.
fn variable(name: &str, taken: &mut BTreeSet<String>) -> String {
    let word: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let word = if word.starts_with(|c: char| c.is_ascii_digit()) { format!("n{word}") } else { word };
    let numbered = (2..).map(|n| format!("{word}_{n}"));
    let free = |w: &String| !RESERVED.contains(&w.as_str()) && !taken.contains(w);
    let found = std::iter::once(word.clone()).chain(numbered).find(free).expect("endless");
    taken.insert(found.clone());
    found
}

/// A role's name as Rust writes it: one that is a word of the language as `r#in`.
pub fn word(role: &str) -> String {
    if RESERVED[2..].contains(&role) { format!("r#{role}") } else { role.into() }
}

/// A value as Rust writes it: a whole number without its point.
fn value(v: f64) -> String {
    match v {
        _ if v.is_nan() => "f64::NAN".into(),
        _ if v.is_infinite() => if v > 0.0 { "f64::INFINITY" } else { "f64::NEG_INFINITY" }.into(),
        _ if v.fract() == 0.0 && v.abs() <= i32::MAX.into() && !(v == 0.0 && v.is_sign_negative()) => format!("{v}"),
        _ => format!("{v:?}"),
    }
}

/// The calls `CALL("name", value)` setting `set`, `call` with its point.
fn sets<'a>(call: &'a str, set: &'a [(String, f64)]) -> impl Iterator<Item = String> + 'a {
    set.iter().map(move |(n, v)| format!("{call}({n:?}, {})", value(*v)))
}

/// One statement: `lead`, then `calls` on it, each on its own line where one line is too long.
fn statement(out: &mut String, lead: &str, calls: &[String]) {
    let line = format!("        {lead}{};", calls.concat());
    if line.len() <= 100 {
        writeln!(out, "{line}").unwrap();
    } else {
        writeln!(out, "        {lead}\n            {};", calls.join("\n            ")).unwrap();
    }
}

/// The `use` of `values` of `module`, on more lines where one is too long.
fn import(module: &str, values: &[&str]) -> String {
    if let [value] = values {
        return format!("use {module}::{value};");
    }
    let line = format!("use {module}::{{{}}};", values.join(", "));
    if line.len() <= 100 {
        return line;
    }
    let mut lines = vec![String::from("   ")];
    for value in values {
        if lines.last().is_some_and(|l| l.len() + value.len() + 2 > 100) {
            lines.push("   ".into());
        }
        write!(lines.last_mut().expect("one is there"), " {value},").unwrap();
    }
    format!("use {module}::{{\n{}\n}};", lines.join("\n"))
}

/// `devices` as a list of string literals.
fn list(devices: &[String]) -> String {
    format!("&{devices:?}")
}

/// A node as the Rust value a pipeline places ([`Pipeline::add`](super::Pipeline::add)).
pub struct Typed {
    /// The module its type lies in.
    pub module: &'static str,
    /// It in that module, by its type (`TYPE::VALUE`), or by its own name where it is a type's
    /// only one.
    pub value: String,
    /// The inputs its node type names: methods of the placed node instance.
    pub inputs: Vec<&'static str>,
    /// The outputs its node type names: fields of the placed node instance.
    pub outputs: Vec<&'static str>,
}

/// The Rust program building `pipeline`, headed by `description` (what it is): a module whose
/// struct [`RENDERER`] builds it in the [`Pipeline`](super::Pipeline) given
/// ([`Build`](super::Build)). Refused where no pipeline could build it: a pipeline holding what
/// only the system sets, a name that is none, an edge marked twice, or edges, node instances and
/// outputs naming what is not there. A node instance is placed as the Rust value `typed` gives of
/// its node's name (or as a generic node instance, [`generic`]); refused where it gives none, or
/// where an edge or an output names what its node type does not. It is the pipeline as built: the
/// knobs of its pipeline's own ([`super::PipelineKnobs`]) are not stated. A choice its pipeline defines is written by its name alone: what it is, no pipeline says.
pub fn written(pipeline: &BuiltPipeline, description: &str, typed: impl Fn(&str) -> Option<Typed>) -> Result<String, String> {
    text(pipeline, description, Some(&|node| typed(node).or_else(|| generic::typed(node))))
}

/// `pipeline` as text telling it from any other, and shown to a person: the statements of the
/// pipeline building it, but each node and each input and output by its name. It is no pipeline
/// ([`written`] gives that): a node is said whether or not it has a value. Refused where
/// [`written`] is for what the pipeline holds.
pub fn by_name(pipeline: &BuiltPipeline) -> Result<String, String> {
    text(pipeline, "", None)
}

/// The Rust value of a node's name.
type Values<'a> = &'a dyn Fn(&str) -> Option<Typed>;

/// [`written`] where `typed` is given, else [`by_name`].
fn text(pipeline: &BuiltPipeline, description: &str, typed: Option<Values>) -> Result<String, String> {
    // Every field named: one added is either written below or the system's.
    let BuiltPipeline { topology, inputs, instances, groups, edges, outputs, without, halves, held, asked, given, opened, stated, back, gated, refused, checked, unoffered, knobs: _, places: _ } = pipeline;
    let set = [!without.is_empty(), !halves.is_empty(), !held.is_empty(), !asked.is_empty(), given.is_some(), !opened.is_empty(), !stated.is_empty(), !back.is_empty(), !gated.is_empty(), !refused.is_empty(), *checked, !unoffered.is_empty()];
    let holding = edges.iter().flat_map(|e| &e.gates).any(|g| g.holds.is_some());
    if set.contains(&true) || holding || inputs.iter().any(|i| !i.knobs.is_empty()) {
        return Err("it holds what only the system sets".into());
    }
    let mut taken = BTreeSet::new();
    let mut named = |what: &str, names: Vec<&String>| -> Result<Vec<(String, String)>, String> {
        let mut all: Vec<(String, String)> = vec![];
        for name in names {
            named_well(what, name)?;
            if all.iter().any(|(n, _)| n == name) {
                return Err(format!("more than one {what} named `{name}`"));
            }
            all.push((name.clone(), variable(name, &mut taken)));
        }
        Ok(all)
    };
    let objects = inputs.iter().map(|i| &i.name).chain(instances.iter().map(|n| &n.id));
    let objects = objects.chain(groups.iter().map(|g| &g.name)).collect();
    let objects = named("input node, node instance or group", objects)?;
    let units = named("unit", topology.units.iter().map(|u| &u.name).collect())?;
    let of = |all: &[(String, String)], what: &str, name: &str| {
        let found = all.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone());
        found.ok_or_else(|| format!("no {what} is named `{name}`"))
    };
    let is_input = |name: &str| inputs.iter().any(|i| i.name == name);
    let is_group = |name: &str| groups.iter().any(|g| g.name == name);
    let given = || edges.iter().map(|e| &e.from).chain(outputs.iter().map(|o| &o.1)).chain(groups.iter().flat_map(|g| &g.members).map(|m| &m.1));
    let mut placed: BTreeMap<&str, Typed> = BTreeMap::new();
    for (n, typed) in instances.iter().filter_map(|n| Some((n, typed?))) {
        let of = typed(&n.node).ok_or_else(|| format!("node instance `{}` is of `{}`, which has no value to place it by", n.id, n.node))?;
        placed.insert(&n.id, of);
    }
    let names = |ports: &[&str], what: &str, end: &End| match ports.contains(&end.port.as_str()) {
        true => Ok(()),
        false => Err(format!("the node type of `{}` names no {what} `{}`", end.instance, end.port)),
    };
    let read = |end: &End| match (is_input(&end.instance), end.port == INPUT_PORT) {
        (true, true) => of(&objects, "input node", &end.instance),
        (true, false) if end.port == TOLD_PORT => Ok(format!("{}.told()", of(&objects, "input node", &end.instance)?)),
        (true, false) if let Some(member) = end.port.strip_prefix(TOLD_PORT).and_then(|m| m.strip_prefix('.')) => {
            Ok(format!("{}.told_of({member:?})", of(&objects, "input node", &end.instance)?))
        }
        (true, false) => Err(format!("input node `{}` gives `{INPUT_PORT}` and `{TOLD_PORT}`, not `{}`", end.instance, end.port)),
        (false, true) if is_group(&end.instance) => of(&objects, "group", &end.instance),
        (false, _) => {
            let instance = of(&objects, "node instance", &end.instance)?;
            match placed.get(end.instance.as_str()) {
                Some(t) => names(&t.outputs, "output", end).map(|()| format!("{instance}.{}", word(&end.port))),
                None => Ok(format!("{instance}.out({:?})", end.port)),
            }
        }
    };
    // An object nothing refers to is held by no variable.
    let used: BTreeSet<&str> = given().chain(edges.iter().map(|e| &e.to)).map(|e| e.instance.as_str()).collect();
    let bound = |used: bool, variable: String| if used { format!("let {variable} = ") } else { String::new() };

    let gated = edges.iter().any(|e| !e.gates.is_empty());
    let mut out = String::new();
    for line in description.lines() {
        writeln!(out, "{}", format!("//! {line}").trim_end()).unwrap();
    }
    writeln!(out, "use mr_core::pipeline::{{Build, {}Pipeline}};", if gated { "Gate, " } else { "" }).unwrap();
    let mut types: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for t in placed.values() {
        types.entry(t.module).or_default().insert(t.value.split("::").next().unwrap_or_default());
    }
    for (module, types) in types {
        writeln!(out, "{}", import(module, &types.into_iter().collect::<Vec<_>>())).unwrap();
    }
    writeln!(out).unwrap();
    writeln!(out, "/// The renderer.\n#[derive(Default)]\npub struct {RENDERER};\n").unwrap();
    writeln!(out, "impl Build for {RENDERER} {{\n    /// Builds it in `s`.\n    fn build(&self, s: &Pipeline) {{").unwrap();
    // A unit driven by one stated later is given it once every unit is there.
    for UnitSpec { name, machine, devices, cores, driver, .. } in topology.units.iter().filter(|u| !u.is_group()) {
        let refers = instances.iter().map(|n| &n.unit).chain(topology.units.iter().map(|u| &u.driver)).chain([&topology.default]);
        let refers = refers.flatten().chain(topology.fallbacks.iter().map(|f| &f.unit));
        let used = refers.chain(topology.units.iter().flat_map(|u| &u.members)).any(|u| u == name) || driver.is_some();
        let lead = format!("{}s.unit({})", bound(used, of(&units, "unit", name)?), list(devices));
        let calls = [format!(".named({name:?})")].into_iter().chain(cores.map(|n| format!(".cores({n})")));
        statement(&mut out, &lead, &calls.chain(machine.far().map(|m| format!(".on_machine({m:?})"))).collect::<Vec<_>>());
    }
    for UnitSpec { name, driver, .. } in &topology.units {
        let Some(driver) = driver else { continue };
        statement(&mut out, &of(&units, "unit", name)?, &[format!(".driven_by({})", of(&units, "unit", driver)?)]);
    }
    for group in topology.units.iter().filter(|u| u.is_group()) {
        let members = group.members.iter().map(|m| of(&units, "unit", m)).collect::<Result<Vec<_>, _>>()?;
        let used = instances.iter().any(|n| n.unit.as_ref() == Some(&group.name));
        let lead = format!("{}s.work_group(&[{}])", bound(used, of(&units, "unit", &group.name)?), members.join(", "));
        statement(&mut out, &lead, &[format!(".named({:?})", group.name)]);
    }
    if let Some(name) = &topology.default {
        statement(&mut out, &format!("s.default_unit({})", of(&units, "unit", name)?), &[]);
    }
    for f in &topology.fallbacks {
        statement(&mut out, &format!("s.fallback({:?}, {})", f.machine, of(&units, "unit", &f.unit)?), &[]);
    }
    for i in inputs {
        let variable = bound(used.contains(i.name.as_str()), of(&objects, "input node", &i.name)?);
        let calls: Vec<String> = [format!(".named({:?})", i.name)].into_iter().chain(sets(".field", &i.fields)).collect();
        statement(&mut out, &format!("{variable}s.input({:?})", i.ty), &calls);
    }
    for n in instances {
        let variable = bound(used.contains(n.id.as_str()), of(&objects, "node instance", &n.id)?);
        let mut calls = vec![format!(".named({:?})", n.id)];
        if let Some(k) = &n.unit {
            calls.push(format!(".within({})", of(&units, "unit", k)?));
        }
        calls.extend(n.api.iter().map(|a| format!(".api({a:?})")));
        if !n.on.is_empty() {
            calls.push(format!(".on({})", list(&n.on)));
        }
        calls.extend(n.by.iter().map(|b| format!(".by({b:?})")));
        calls.extend(n.of.iter().map(|t| format!(".of({t:?})")));
        calls.extend(n.choices.iter().map(|c| format!(".choice({c:?})")));
        calls.extend(sets(".knob", &n.knobs));
        let value = placed.get(n.id.as_str()).map(|t| &t.value);
        let made = value.map_or_else(|| format!("instance({:?})", n.node), |value| format!("add({value})"));
        statement(&mut out, &format!("{variable}s.{made}"), &calls);
    }
    // A group given one stated later is given its members once every group is there.
    let mut later = vec![];
    for (k, g) in groups.iter().enumerate() {
        let variable = of(&objects, "group", &g.name)?;
        let given = |(m, from): &(String, End)| Ok(format!(".member({m:?}, {})", read(from)?));
        let members = g.members.iter().map(given).collect::<Result<Vec<String>, String>>()?;
        let waits = g.members.iter().any(|(_, from)| groups[k..].iter().any(|h| h.name == from.instance));
        let lead = format!("{}s.group({:?})", bound(waits || used.contains(g.name.as_str()), variable.clone()), g.ty);
        let named = format!(".named({:?})", g.name);
        if waits {
            statement(&mut out, &lead, &[named]);
            later.push((variable, members));
        } else {
            statement(&mut out, &lead, &[vec![named], members].concat());
        }
    }
    for (variable, members) in &later {
        statement(&mut out, variable, members);
    }
    for e in edges {
        if is_group(&e.to.instance) {
            return Err(format!("edge {} -> {}: a group reads nothing: its members are given where it is stated", e.from, e.to));
        }
        if is_input(&e.to.instance) {
            return Err(format!("edge {} -> {}: an input node reads nothing", e.from, e.to));
        }
        let (to, from) = (of(&objects, "node instance", &e.to.instance)?, read(&e.from)?);
        let mut calls: Vec<String> = e.timing.mark().iter().map(|m| format!(".{m}()")).collect();
        calls.extend(sets(".knob", e.timing.knobs()));
        calls.extend(e.observe.iter().map(|n| format!(".observe({n:?})")));
        calls.extend(e.gates.iter().map(|g| format!(".gate(Gate::default(){})", sets(".knob", &g.knobs).collect::<String>())));
        // An input is a method, the marks on the value read.
        if let Some(t) = placed.get(e.to.instance.as_str()) {
            // Into a member of a list: the list's method, its number said on the value too.
            let member = crate::lists::member(&e.to.port).filter(|m| t.inputs.contains(&m.0));
            let port = member.map_or(e.to.port.as_str(), |m| m.0);
            if member.is_none() {
                names(&t.inputs, "input", &e.to)?;
            }
            calls.splice(0..0, member.map(|m| format!(".numbered({})", m.1)));
            let mut lead = format!("{to}.{}({from}", word(port));
            calls.last_mut().unwrap_or(&mut lead).push(')');
            statement(&mut out, &lead, &calls);
        } else {
            statement(&mut out, &format!("{to}.read({:?}, {from})", e.to.port), &calls);
        }
    }
    let shown = outputs.iter().map(|o| &o.0).chain(edges.iter().filter_map(|e| e.observe.as_ref()));
    let mut taken = BTreeSet::new();
    for name in shown {
        named_well("output or observed edge", name)?;
        if !taken.insert(name) {
            return Err(format!("more than one output or observed edge named `{name}`"));
        }
    }
    for (name, end) in outputs {
        statement(&mut out, &format!("s.output({})", read(end)?), &[format!(".named({name:?})")]);
    }
    writeln!(out, "    }}\n}}").unwrap();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Pipeline;

    crate::parts! { Planted { SomeWalk = "some_walk", OtherWalk = "other_walk" } }

    /// A node instance of a node given as a Rust value is placed as one: the inputs its type names
    /// methods, their marks on the value read, its outputs fields; so is a generic node instance.
    /// By name, each is what the pipeline names. One given as no value, or an edge or an output its
    /// node type does not name, is refused.
    #[test]
    fn a_node_instance_is_written_as_the_rust_value_of_its_node() {
        let s = Pipeline::default();
        let eye = s.input("some category").named("eye");
        let walk = s.add(Planted::SomeWalk).named("walk").knob("far", 9);
        let more = s.add(Planted::OtherWalk).named("more");
        let cut = s.add(generic::Split).named("cut").by("some way").of("some category");
        walk.read("rays", eye);
        walk.read("in", eye).late();
        walk.read("rays.2", eye).late();
        more.read("rays", walk.out("hits")).asynchronous().knob("waiting", 2);
        cut.whole(more.out("hits"));
        s.output(cut.pieces).named("shown");
        let values = [("some_walk", "Walk::Some"), ("other_walk", "OtherWalk")];
        let typed = |node: &str| {
            let (_, value) = values.iter().find(|(n, _)| *n == node)?;
            Some(Typed { module: "some_library::parts", value: value.to_string(), inputs: vec!["rays", "in"], outputs: vec!["hits"] })
        };
        let pipeline = s.built().unwrap();
        let pipeline_code = written(&pipeline, "", typed).unwrap();
        let (head, body) = pipeline_code.split_once("\n\n").unwrap();
        assert_eq!(head, "use mr_core::pipeline::{Build, Pipeline};\nuse mr_core::pipeline::generic::Split;\nuse some_library::parts::{OtherWalk, Walk};");
        let lines = |body: &str| body.lines().map(|l| l.trim().to_string()).skip_while(|l| !l.starts_with("let eye")).skip(1).collect::<Vec<_>>();
        assert_eq!(lines(body), [
            "let walk = s.add(Walk::Some).named(\"walk\").knob(\"far\", 9);",
            "let more = s.add(OtherWalk).named(\"more\");",
            "let cut = s.add(Split).named(\"cut\").by(\"some way\").of(\"some category\");",
            "walk.rays(eye);",
            "walk.r#in(eye.late());",
            "walk.rays(eye.numbered(2).late());",
            "more.rays(walk.hits.asynchronous().knob(\"waiting\", 2));",
            "cut.whole(more.hits);",
            "s.output(cut.pieces).named(\"shown\");",
            "}",
            "}",
        ]);
        let named = lines(&by_name(&pipeline).unwrap());
        assert_eq!(named[..5], [
            "let walk = s.instance(\"some_walk\").named(\"walk\").knob(\"far\", 9);",
            "let more = s.instance(\"other_walk\").named(\"more\");",
            "let cut = s.instance(\"split\").named(\"cut\").by(\"some way\").of(\"some category\");",
            "walk.read(\"rays\", eye);",
            "walk.read(\"in\", eye).late();",
        ]);
        let refused = |change: fn(&mut BuiltPipeline)| {
            let mut g = pipeline.clone();
            change(&mut g);
            written(&g, "", typed).unwrap_err()
        };
        assert_eq!(refused(|g| g.instances[0].node = "plain".into()), "node instance `walk` is of `plain`, which has no value to place it by");
        assert_eq!(refused(|g| g.edges[0].to.port = "own".into()), "the node type of `walk` names no input `own`");
        assert_eq!(refused(|g| g.edges[3].from.port = "truth".into()), "the node type of `walk` names no output `truth`");
    }
}
