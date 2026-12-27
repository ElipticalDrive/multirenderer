//! Every scalar function of every component of the library takes its arguments in the order of
//! its reads, as the scalar API passes them (the order stands only in the Rust text of the
//! function, so no declaration says it): each component's node `c` of the structure its check makes
//! (`mr_core::check::check_program`, unfused) has the source of its scalar functions' builds
//! written by the scalar API itself (`Backend::sources_of`, the code a fused build is made from), and
//! all of them are type checked by rustc as one crate (`Backend::type_checked`, nothing made or run); a
//! function that does not check is named with its component. A component or function with
//! no source is listed with why, never left out silently.
//!
//! The open functions too, which are built only inside a caller: the structure of each component's
//! check compiled fused as a run makes it (`mr_core::check::fused_check_plan`), every scalar
//! function of every node of it that is not among the unfused ones (the same text is checked
//! once) is type checked in the same way, an open function inside the build of its caller. A
//! failure names the component and the function whose build holds it (`node.function`).
//!
//! And from the components' texts: the dynamic form a component writes calls the element functions
//! its scalar code names (as the library holds that code, whatever wrote it), itself or through
//! other functions of its file, or goes with them to one function of the file, and does not state
//! again what they work out.
use crate::naming;
use mr_core::Domain;
use mr_core::check::{check_program, fused_check_plan};
use std::collections::{HashMap, HashSet};
use std::fs;

#[test]
fn every_scalar_function_takes_its_arguments_in_the_order_of_its_reads() {
    let lib = mr_parts::library();
    let backend = mr_testing::fusing_backend(&lib).expect("a native API that fuses");
    let (mut units, mut listed, mut failed) = (vec![], vec![], vec![]);
    let (mut without, mut open_total) = (0, 0);
    for &(name, _) in lib.components() {
        let program = match check_program(&lib, name) {
            Ok(p) => p,
            Err(why) => {
                without += 1;
                listed.push(format!("{name}: no structure of its check: {why}"));
                continue;
            }
        };
        let (made, left) = backend.sources_of(program.plan(), "c");
        units.extend(made.into_iter().map(|(f, text)| (format!("{name} ({f})"), text)));
        open_total += left.iter().filter(|(_, why)| why.starts_with("open")).count();
        listed.extend(left.into_iter().map(|(f, why)| format!("{name} ({f}): {why}")));
    }
    let unfused = units.len();
    // The same structures fused: what is not yet checked, and the open functions of node `c` built
    // in.
    let mut seen: HashSet<String> = units.iter().map(|(_, text)| text.clone()).collect();
    let (mut fused_failed, mut opens, mut open_listed) = (0, 0, vec![]);
    for &(name, _) in lib.components() {
        let plan = match fused_check_plan(&lib, name) {
            Ok(p) => p,
            Err(why) => {
                fused_failed += 1;
                listed.push(format!("{name}: no fused structure of its check: {why}"));
                continue;
            }
        };
        for node in plan.nodes.iter().map(|n| n.id.clone()) {
            let (made, _) = backend.sources_of(&plan, &node);
            for (f, text) in made {
                if seen.insert(text.clone()) {
                    units.push((format!("{name} ({f})"), text));
                }
            }
        }
        // The open functions of node `c` an inlined read of a fused function calls.
        let inlined: HashSet<(usize, usize)> = plan.inline.iter().filter_map(|&(n, _, input)| plan.writer.get(&plan.nodes[n].bound[input]?).copied()).collect();
        let checked = plan.nodes.iter().position(|n| n.id == "c").expect("the checked node");
        for (f, d) in plan.nodes[checked].decl.functions.iter().enumerate() {
            if d.domain != Domain::Open {
                continue;
            }
            match inlined.contains(&(checked, f)) {
                true => opens += 1,
                false => open_listed.push(format!("{name} ({}): open, called by no fused function of its structure", plan.name(checked, f))),
            }
        }
    }
    failed.extend(backend.type_checked(&units));
    println!(
        "{unfused} functions type checked unfused, {} more as built fused; not covered: {without} components without a structure of their check, {fused_failed} without a fused one, {} open functions of {open_total} (covered through a fused caller: {opens}), the rest below:\n{}\n{}",
        units.len() - unfused,
        open_listed.len(),
        listed.join("\n"),
        open_listed.join("\n")
    );
    assert!(!units.is_empty());
    let report: Vec<String> = failed.iter().map(|(n, why)| format!("{n}:\n{why}")).collect();
    assert!(failed.is_empty(), "{} functions do not check:\n{}", failed.len(), report.join("\n"));
}

/// The element functions the scalar code `entry` names (`PATH::{NAME, ...}`), each by its last name,
/// whatever chooses its types: of a choice (`$with`, `$holds` .. `$else` .. `$end`) the first way.
fn elements_named(entry: &str) -> Vec<String> {
    let mut left_out = false;
    let mut chosen = String::new();
    for line in entry.lines().map(str::trim) {
        match line {
            "$else" => left_out = true,
            "$end" => left_out = false,
            l if left_out || l.starts_with("$with ") || l.starts_with("$holds ") => {}
            l => chosen.push_str(l),
        }
    }
    let names = chosen.split_once('{').and_then(|(_, n)| n.rsplit_once('}')).map_or("", |(n, _)| n);
    // The commas between names stand in no `<..>`.
    let mut depth = 0;
    let between = |c: char| {
        depth += i32::from(c == '<') - i32::from(c == '>');
        c == ',' && depth == 0
    };
    names.split(between).filter_map(|n| n.rsplit("::").next()).map(|n| n.trim().to_string()).collect()
}

/// The dynamic forms `text` writes: each `impl DynNode`, to the brace closing it at the line's
/// start, and each `called!`, to the `);` ending its last line.
fn dynamic_forms(text: &str) -> String {
    let (mut out, mut ends) = (String::new(), None);
    for line in text.lines() {
        let begins = match line {
            l if l.starts_with("impl") && l.contains("DynNode for ") => Some("}"),
            l if l.starts_with("crate::called::called!(") => Some(");"),
            _ => None,
        };
        ends = ends.or(begins);
        if let Some(end) = ends {
            out.extend([line, "\n"]);
            if line == end || end == ");" && line.ends_with(end) && !line.starts_with(' ') {
                ends = None;
            }
        }
    }
    out
}

/// The functions the component's code `code` writes, by name: each its text after its name, to the
/// brace closing it at its own indent.
fn functions(code: &str) -> HashMap<&str, String> {
    let (mut out, mut open): (HashMap<&str, String>, _) = (HashMap::new(), None);
    for line in code.lines() {
        let before = line.split_once("fn ").filter(|(b, _)| b.split_whitespace().all(|w| w == "const" || w.starts_with("pub")));
        if let (None, Some((before, rest))) = (open, before) {
            let name = &rest[..rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len())];
            open = Some((name, before.len() - before.trim_start().len()));
            out.entry(name).or_default().push_str(&rest[name.len()..]);
            open = open.filter(|_| !line.ends_with('}'));
        } else if let Some((name, indent)) = open {
            out.entry(name).or_default().extend([line, "\n"]);
            open = open.filter(|_| line.trim() != "}" || line.len() != indent + 1);
        }
    }
    out
}

/// The names `text` calls, names by a path (`Node::toned`, the last of it) or hands on last to a call,
/// being none it binds itself (`run(self, io, graded)`).
fn called(text: &str) -> HashSet<&str> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let names = text.split(|c: char| !word(c)).filter(|w| !w.is_empty());
    let at = |w: &str| w.as_ptr() as usize - text.as_ptr() as usize;
    names.filter(|w| {
        let after = &text[at(w) + w.len()..];
        let handed = after.starts_with(')') && !text.contains(&format!("let {w} "));
        after.starts_with('(') || after.starts_with("::<") || text[..at(w)].ends_with("::") || handed
    }).collect()
}

/// `text` without the roles it names (`Out::hits`): each is a port's, whatever function is called alike.
fn less_roles(text: &str) -> String {
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '#';
    let mut parts = text.split("::");
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let role = ["In", "Out"].iter().any(|r| out.strip_suffix(r).is_some_and(|b| !b.ends_with(word)));
        out += "::";
        out += if role { part.trim_start_matches(word) } else { part };
    }
    out
}

/// Of the element functions `elements` of a component whose code is `code`, those its dynamic form
/// (`forms`, [`dynamic_forms`]) does not call: neither at once nor through other functions of the
/// file, nor does it and the element function go to one function of the file working it out.
fn uncalled<'a>(elements: &'a [String], forms: &str, code: &str) -> Vec<&'a str> {
    let (forms, code) = (&less_roles(forms), &less_roles(code));
    let functions = functions(code);
    // A form stated by `called!` is given its element function, not calling it.
    let given = forms.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|_| forms.contains("called!("));
    let mut reached: HashSet<&str> = called(forms).into_iter().chain(given).collect();
    let mut new: Vec<&str> = reached.iter().copied().collect();
    while let Some(name) = new.pop() {
        let Some(text) = functions.get(name).filter(|_| !elements.iter().any(|e| e == name)) else { continue };
        new.extend(called(text).into_iter().filter(|n| reached.insert(n)));
    }
    let shared = |e: &str| functions.get(e).is_some_and(|text| called(text).iter().any(|n| functions.contains_key(n) && reached.contains(n)));
    elements.iter().map(String::as_str).filter(|e| !reached.contains(e) && !shared(e)).collect()
}

/// Planted: a form calling its element function, through another function of the file or not; one
/// going where the element function goes; and one stating again what it works out, which is told,
/// though a value of it and the role it is written to bear the function's name.
#[test]
fn a_dynamic_form_stating_its_element_function_again_is_told() {
    let element = "pub fn hits(x: u32) -> u32 {\n    one(x) + 1\n}\n\nfn one(x: u32) -> u32 {\n    x\n}\n";
    let told = |call: &str, more: &str| {
        let forms = format!("impl DynNode for Node {{\n    fn call(&mut self, _: usize, io: &mut Io) {{\n        {call}\n    }}\n}}\n");
        uncalled(&["hits".to_string()], &forms, &format!("{element}{forms}{more}")).len()
    };
    let run = |does: &str| format!("impl Node {{\n    fn run(&self, io: &mut Io) {{\n        {does}\n    }}\n}}\n");
    assert_eq!(told("io.write(Out::hits, hits(2));", ""), 0);
    assert_eq!(told("self.run(io)", &run("io.write(Out::hits, hits(2));")), 0);
    assert_eq!(told("io.write(Out::hits, one(2) + 1);", ""), 0);
    assert_eq!(told("let hits = 2 + 1; io.write(Out::hits, hits);", ""), 1);
    assert_eq!(told("self.run(io)", &run("io.write(Out::hits, 2 + 1);")), 1);
}

#[test]
fn a_dynamic_form_calls_the_element_functions_its_component_names() {
    let lib = mr_parts::library();
    let mut files = vec![];
    ["components", "edges"].iter().for_each(|kind| naming::files(&naming::root().join(naming::PARTS).join(kind), false, &mut files));
    let (mut held, mut elsewhere, mut apart) = (0, vec![], vec![]);
    for file in files.iter().filter(|f| f.ends_with("mod.rs")) {
        let text = fs::read_to_string(file).unwrap();
        let name = file.parent().and_then(|d| d.file_name()).unwrap_or_default().to_string_lossy();
        let Some(entry) = lib.component(&name).and_then(|c| c.code("scalar")) else { continue };
        if !entry.split('{').next().is_some_and(|path| path.contains(&format!("::{name}::"))) {
            elsewhere.push(format!("{name}: its element functions are shared code's"));
            continue;
        }
        let code = naming::code_of(&text);
        let (elements, forms) = (elements_named(entry), dynamic_forms(&code));
        assert!(!elements.is_empty(), "{name}: no element function read in its scalar code:\n{entry}");
        if forms.is_empty() {
            elsewhere.push(format!("{name}: its dynamic form is shared code's"));
            continue;
        }
        held += 1;
        apart.extend(uncalled(&elements, &forms, &code).into_iter().map(|e| format!("{name}: `{e}`")));
    }
    println!("{held} components held to their element functions; not held:\n{}", elsewhere.join("\n"));
    assert!(held > 0);
    assert!(apart.is_empty(), "element functions their component's dynamic form does not call:\n{}", apart.join("\n"));
}
