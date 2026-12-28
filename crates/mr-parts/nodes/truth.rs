//! A node giving, beside an output, the truth that output approximates (`Port::truth_of`) works it
//! out in a function of its own, so a pipeline reading only the contract never runs it. Shown of
//! each that maps a colour, behind a pipeline's (`tests/light_asked_of_nodes.rs` shows it of an open
//! one): its contract alone read, the truth's function is not run; the truth alone read, it is.
use mr_core::meta::meaning;
use mr_core::{BuiltPipeline, Domain, Meaning, Options, Write};
use mr_testing::{behind_the_output, end, made, pipeline_fed};

use crate::nodes::Tested;

pub fn test(of: &Tested, name: &str) {
    let (lib, c) = (&of.lib, of.node(name));
    for truth in (0..c.outputs.len()).filter(|&o| c.outputs[o].truth_of.is_some()) {
        let writes = |w: &Write| matches!(w, Write::Output { port, .. } if *port == truth);
        let f = c.functions.iter().find(|f| f.writes.iter().any(writes)).expect("a function writing the truth");
        assert!(f.writes.len() == 1, "{name}.{} writes a truth and more", f.name);
        println!("{name}.{} writes the truth `{}` alone", f.name, c.outputs[truth].name);
        if meaning(lib, &c) == Some(Meaning::Generator) || f.domain == Domain::Open {
            continue;
        }
        let mut g = behind_the_output(lib, &pipeline_fed("spine"), name);
        let call = format!("post.{}", f.name);
        let calls = |g: &BuiltPipeline| made(g, lib, Options::default()).expect("the CPU").calls();
        let contract = calls(&g);
        assert!(contract.iter().any(|c| c.starts_with("post.")), "{name}: the contract is worked out: {contract:?}");
        assert!(!contract.contains(&call), "{name}: a truth nothing reads is worked out: {contract:?}");
        g.outputs[0].1 = end(&format!("post.{}", c.outputs[truth].name));
        let read = calls(&g);
        assert!(read.contains(&call), "{name}: the truth read is worked out: {read:?}");
        println!("{name}: its truth is worked out only where it is read");
    }
}
