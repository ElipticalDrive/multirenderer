//! The pipeline's chain of post effects. In its divided form ([`mr_testing::divided`]), run after a
//! pipeline on its outputs: a tone curve run by
//! the chain is the curve worked on the host, before and after its knob changes; a type
//! nothing given is of is refused by name; a history begins with the run's own colours, and a
//! restart drops the one an effect holds; and of
//! two outputs of one type, each fed by its own view, the chain refines the one it names, given
//! the view feeding it, and says which it could refine where it names none; and an effect gives
//! its colours in the form the view feeding the output refined asks, the headroom among it.
//!
//! The effects as nodes the builder inserts ([`mr_core::pipeline::Builder::build`]): each the spine feeds as its divided
//! form (what an effect works out is held to its reference on its own inputs, nodes.rs); a
//! picture on the GPU stays there; a part of the view only an effect reads is given; an effect is
//! on a unit it has code for, or refused by name; the nodes keep their names as others come and go.
//!
//! The step closing every chain: a picture made for a second view of another size comes out at the
//! size of the view handed in, each pixel the mean over what it covers; at the view's size no
//! node instance is added; the effects before it work on the picture as made, and are given nothing
//! of another size; which node stands there is chosen among those declaring it.
use mr_core::compile::Output;
use mr_core::input::InputElement;
use mr_core::{Node, BuiltPipeline, Options};
use mr_core::pipeline::chain::{Effect, bare, closing, names, places};
use mr_core::pipeline::{Builder, Settings, chain};
use mr_testing::divided::Chain;
use mr_testing::numbered;
use mr_testing::scaled::{SCALED, scaled};
use mr_testing::{compiled, pipeline_fed, outputs_at};

const SIZE: [u32; 2] = [64, 40];

/// The view `g` is given at [`SIZE`], as the pipeline holds it: holding every part its type gives
/// on demand (the view's number, 1, among them), which the chain drops where no effect reads
/// it.
fn view(g: &BuiltPipeline) -> (String, InputElement, Vec<u32>) {
    view_at(g, 1)
}

/// The view of [`view`], its number `number`.
fn view_at(g: &BuiltPipeline, number: u32) -> (String, InputElement, Vec<u32>) {
    let mut sized = mr_parts::sized(g, SIZE).unwrap();
    assert_eq!(sized.len(), 1, "one view");
    let (name, element, _) = sized.remove(0);
    let port = mr_core::input::stored_type(&mr_parts::library(), &element.ty).unwrap();
    let all = port.parts.as_ref().map_or(0, |p| (1 << p.parts.len()) - 1);
    let whole = port.holding(all);
    let spec = g.inputs.iter().find(|i| i.name == name).unwrap();
    let mut fields = spec.fields.clone();
    fields.extend([("w".into(), SIZE[0] as f64), ("h".into(), SIZE[1] as f64), ("number".into(), number as f64)]);
    let fields: Vec<_> = fields.into_iter().filter(|(f, _)| whole.stored.unwrap().fields.iter().any(|x| x.name == f)).collect();
    let words = mr_core::input::with_fields(&whole, None, &fields).unwrap().unwrap();
    (name, InputElement::given(&element.ty, &port, all), words)
}

/// `g` giving besides its outputs the first node output of each type it gives none of (named
/// `INSTANCE_PORT`), as an output named for what it gives is added for a post effect needing it.
fn giving_more(g: &BuiltPipeline) -> BuiltPipeline {
    let lib = mr_parts::library();
    let ty = |instance: &str, port: &str| {
        let n = g.instances.iter().find(|n| n.id == instance).unwrap();
        lib.node(&n.node).unwrap().outputs.iter().find(|o| o.name == port).unwrap().category_name()
    };
    let mut made = g.clone();
    let mut given: Vec<String> = g.outputs.iter().map(|(_, e)| ty(&e.instance, &e.port)).collect();
    for n in &g.instances {
        for o in &lib.node(&n.node).unwrap().outputs {
            let t = o.category_name();
            if o.stored.is_some() && !given.contains(&t) {
                mr_testing::show(&mut made, &format!("{}_{}", n.id, o.name), &format!("{}.{}", n.id, o.name));
                given.push(t);
            }
        }
    }
    made
}

/// One run of `g`'s outputs at [`SIZE`]; `None` where its devices cannot be opened here.
fn outputs(g: &BuiltPipeline) -> Option<Vec<Output>> {
    let mut p = compiled(g, &mr_parts::library(), Options::default())?.unwrap_or_else(|e| panic!("{e:?}"));
    Some(outputs_at(&mut p, SIZE).unwrap_or_else(|e| panic!("{e}")))
}

/// The name of the first post effect of the library (an output carrying an input, no reference)
/// that `fits`.
fn effect_where(fits: impl Fn(&Node) -> bool) -> String {
    let lib = mr_parts::library();
    let effects = lib.nodes().iter().map(|(n, _)| *n).filter(|n| !n.ends_with("_reference"));
    let carrying = |c: &Node| c.outputs.len() == 1 && !c.outputs[0].carries.is_empty();
    effects.filter_map(|n| Some((n, lib.node(n)?))).find(|(_, c)| carrying(c) && fits(c)).unwrap().0.into()
}

/// What job of its type `c` does, as its reference says.
fn job(c: &Node) -> Vec<(&'static str, &'static str)> {
    mr_core::meta::job(&mr_parts::library().made(), c)
}

/// The tone curve whose words state the curve this file works on the host, computed (its one
/// knob `white`; a table of it has more).
fn curve(c: &Node) -> bool {
    let computed = c.knobs.len() == 1;
    job(c).contains(&("effect", "curve")) && c.doc.contains("c (1 + c / white²) / (1 + c)") && computed
}

/// An effect with an input of the type it gives other than the one it carries: its history.
fn holding_history(c: &Node) -> bool {
    let out = &c.outputs[0];
    c.inputs.iter().any(|i| i.ty == out.ty && i.name != out.carries[0])
}

fn floats(o: &Output) -> Vec<f32> {
    o.words.iter().map(|w| f32::from_bits(*w)).collect()
}

/// A tone curve run by the chain is the curve worked on the host, before and after `white`
/// changes.
#[test]
fn a_tone_curve_is_the_curve_on_the_host() {
    let g = pipeline_fed("spine");
    let Some(given) = outputs(&g) else { return };
    let colours = floats(&given[0]);
    let mut chain = Chain::new(mr_parts::library(), vec![Effect::new(&effect_where(curve), &[("white", 4.0)])]);
    for white in [4.0f32, 1.5] {
        chain.set_knob(0, "white", white as f64).unwrap();
        let toned = floats(&chain.run_once(&g, &given, &[view(&g)]).unwrap());
        let w2 = white * white;
        let want: Vec<f32> = colours.iter().map(|&c| {
            let c = if c > 0.0 { c } else { 0.0 };
            c * (1.0 + c / w2) / (1.0 + c)
        }).collect();
        assert_eq!(toned.len(), want.len());
        let off: Vec<_> = toned.iter().zip(&want).filter(|(a, b)| a.to_bits() != b.to_bits()).collect();
        assert!(off.is_empty(), "{} at white {white}: {} off, as {:?}", effect_where(curve), off.len(), &off[..off.len().min(3)]);
    }
}

/// The type of `g`'s first output.
fn given_type(g: &BuiltPipeline) -> String {
    let lib = mr_parts::library();
    let e = &g.outputs[0].1;
    let n = g.instances.iter().find(|n| n.id == e.instance).unwrap();
    lib.node(&n.node).unwrap().outputs.iter().find(|o| o.name == e.port).unwrap().category_name()
}

/// The post effects refining what `g` gives at its first output (one output carrying an input
/// of that output's type) and reading nothing but what its outputs give and the view, with a
/// reference.
fn fed_effects(g: &BuiltPipeline) -> Vec<(&'static str, Node)> {
    let lib = numbered::library();
    let (shown, viewed) = (given_type(g), view(g).1.ty);
    let types: Vec<String> = (0..g.outputs.len()).map(|k| {
        let e = &g.outputs[k].1;
        let n = g.instances.iter().find(|n| n.id == e.instance).unwrap();
        lib.node(&n.node).unwrap().outputs.iter().find(|o| o.name == e.port).unwrap().category_name()
    }).chain([viewed]).collect();
    let reference = |c: &Node| mr_core::meta::meaning(&lib, c) == Some(mr_core::Meaning::Reference);
    let refining = |c: &Node| c.outputs.len() == 1 && !c.outputs[0].carries.is_empty() && c.outputs[0].category_name() == shown;
    let fed = |c: &Node| c.inputs.iter().all(|i| types.contains(&i.category_name()));
    lib.nodes().iter().map(|(n, _)| *n).filter_map(|n| Some((n, lib.node(n)?)))
        .filter(|(_, c)| refining(c) && fed(c) && !reference(c) && mr_core::scoring::has_reference(&lib, c)).collect()
}

/// `effect` run by a chain on `given`, the outputs of `g`, for two runs, with the
/// view as the pipeline holds it ([`view`]); and the rounding bound its chain's
/// nodes state.
fn chained(g: &BuiltPipeline, given: &[Output], effect: &str) -> Result<(Vec<Vec<u32>>, u64), String> {
    let lib = numbered::library();
    let mut chain = Chain::new(numbered::library(), vec![Effect::new(effect, &[])]);
    let seen = view(g);
    let mut all: Vec<_> = given.iter().map(|o| (InputElement { ty: o.ty.clone(), parts: o.parts.clone() }, vec![])).collect();
    all.push((seen.1.clone(), vec![]));
    let bound = mr_testing::rounding_bound(&lib, &chain.built(&all, chain.refines(given)?)?);
    let runs = (0..2).map(|_| chain.run_once(g, given, std::slice::from_ref(&seen)).map(|o| o.words.to_vec())).collect::<Result<_, _>>()?;
    Ok((runs, bound))
}

/// An effect needing a type nothing given is of is refused, naming the type: one reading a type
/// other than the one it refines and the view's, given only those two.
#[test]
fn a_missing_type_is_refused_by_name() {
    let lib = mr_parts::library();
    let view = view(&pipeline_fed("spine")).1;
    let refined = |c: &Node| c.inputs.iter().find(|i| i.name == c.outputs[0].carries[0]).unwrap().category_name();
    let others = |c: &Node| -> Vec<String> {
        let own = [refined(c), view.ty.clone()];
        c.inputs.iter().map(|i| i.category_name()).filter(|t| !own.contains(t)).collect()
    };
    let name = effect_where(|c| !holding_history(c) && !others(c).is_empty());
    let c = lib.node(&name).unwrap();
    let chain = Chain::new(lib, vec![Effect::new(&name, &[])]);
    let given = [(InputElement::of(&refined(&c), &[]), vec![]), (view.clone(), vec![])];
    let refused = chain.built(&given, 0).unwrap_err();
    assert!(refused.contains(&format!("`{}`", others(&c)[0])), "{refused}");
}

/// The view asking headroom 2, a colour of 3 leaves the chain above full white, by a planted
/// effect halving it and by the tone curve alike: what is mapped to a display. Asking none, each
/// effect clips at full white, in the same chain, and again as before once it asks 2 again.
#[test]
fn an_effect_keeps_the_headroom_the_view_asks() {
    use mr_testing::planted::bare;
    let g = pipeline_fed("spine");
    let Some(given) = outputs(&g) else { return };
    let bright = vec![0; given[0].words.len()].into_iter().map(|_: u32| 3.0f32.to_bits()).collect::<Vec<_>>();
    let given = [Output { words: bright.into(), ..given[0].clone() }];
    let seen = view(&g);
    let asking = |headroom: f64| {
        let mut g = g.clone();
        g.inputs.iter_mut().filter(|i| i.name == seen.0).for_each(|i| i.fields.push(("headroom".into(), headroom)));
        g
    };
    let curved = effect_where(curve);
    for (effect, least) in [(bare::HALVED, 1.5), (curved.as_str(), 1.3)] {
        let mut chain = Chain::new(bare::library().into_library(), vec![Effect::new(effect, &[])]);
        for (headroom, least, most) in [(2.0, least, 4.0), (0.0, 1.0, 1.0), (2.0, least, 4.0)] {
            let made = floats(&chain.run_once(&asking(headroom), &given, std::slice::from_ref(&seen)).unwrap());
            let off = made.iter().find(|c| !(least..=most).contains(*c));
            assert_eq!(off, None, "{effect} at headroom {headroom}: not {least} to {most}");
        }
    }
}

/// `o`, colours, each half as bright.
fn halved(o: &Output) -> Output {
    let words: Vec<u32> = floats(o).iter().map(|f| (f * 0.5).to_bits()).collect();
    Output { words: words.into(), ..o.clone() }
}

/// The first effect holding a history that `fits` and reads nothing but the type it refines and
/// the view's: all these tests give.
fn accumulating(g: &BuiltPipeline, fits: impl Fn(&Node) -> bool) -> Vec<Effect> {
    let types = [given_type(g), view(g).1.ty];
    let fed = |c: &Node| c.inputs.iter().all(|i| types.contains(&i.category_name()));
    vec![Effect::new(&effect_where(|c| holding_history(c) && fed(c) && fits(c)), &[("weight", 0.25)])]
}

/// An effect blending with its history as it is shows a fresh chain's first run as given, bit
/// for bit: the history begins with the run's own colours, not with black.
#[test]
fn a_history_begins_with_the_runs_own_colours() {
    let g = pipeline_fed("spine");
    let Some(given) = outputs(&g) else { return };
    let effects = accumulating(&g, |c| job(c).contains(&("rejection", "none")));
    let first = Chain::new(mr_parts::library(), effects).run_once(&g, &given, &[view(&g)]).unwrap();
    assert!(first.words == given[0].words, "the first run is not the colours given");
}

/// An effect's history is kept between runs (a run is not a fresh chain's first on the same
/// input where another picture came before), and a restart drops it: the chain's run after one
/// is a fresh chain's first.
#[test]
fn a_restart_drops_the_history_giving_a_fresh_chains_first_run() {
    let g = pipeline_fed("spine");
    let Some(given) = outputs(&g) else { return };
    let effects = || accumulating(&g, |_| true);
    let later = vec![halved(&given[0])];
    let fresh = Chain::new(mr_parts::library(), effects()).run_once(&g, &later, &[view(&g)]).unwrap().words;
    let mut chain = Chain::new(mr_parts::library(), effects());
    let runs: Vec<_> = [&given[..1], &later, &later, &later].map(|o| chain.run_once(&g, o, &[view(&g)]).unwrap().words).into();
    assert_ne!(runs[1], fresh, "the history kept");
    assert_ne!(runs[3], fresh, "no jump: the history is used");
    chain.restart();
    assert_eq!(chain.run_once(&g, &later, &[view(&g)]).unwrap().words, fresh, "after a jump: as fresh");
}

/// `name` of `g`'s second copy in [`twice`].
fn second(name: &str) -> String {
    format!("{name}_2")
}

/// `g` beside a copy of itself, every name of the copy (nodes, input nodes, groups, outputs)
/// [`second`], but the one world both show: two outputs of each type, each fed by its own view.
fn twice(g: &BuiltPipeline) -> BuiltPipeline {
    let world = mr_testing::world(g);
    let second = |n: &str| if n == world { n.to_string() } else { second(n) };
    let mut copy = g.clone();
    copy.inputs.retain(|i| i.name != world);
    copy.instances.iter_mut().for_each(|n| n.id = second(&n.id));
    copy.inputs.iter_mut().for_each(|i| i.name = second(&i.name));
    copy.groups.iter_mut().for_each(|gr| {
        gr.name = second(&gr.name);
        gr.members.iter_mut().for_each(|(_, e)| e.instance = second(&e.instance));
    });
    copy.edges.iter_mut().for_each(|e| (e.from.instance, e.to.instance) = (second(&e.from.instance), second(&e.to.instance)));
    copy.outputs.iter_mut().for_each(|(n, e)| (*n, e.instance) = (second(n), second(&e.instance)));
    let mut both = g.clone();
    both.instances.extend(copy.instances);
    both.inputs.extend(copy.inputs);
    both.groups.extend(copy.groups);
    both.edges.extend(copy.edges);
    both.outputs.extend(copy.outputs);
    both
}

/// Of two outputs of one type, each fed by its own view, the chain refines the one it names,
/// given the view feeding it alone: an effect refining the spine's colours and reading the
/// view's number, run on [`twice`] the spine, the
/// second copy's colours halved and its view at another run, gives on each output named what
/// the chain gives on that output and its view alone, and the two differ. Named none, it says
/// the outputs it could refine; named one the pipeline lacks or of another type, it says so.
#[test]
fn of_two_outputs_of_one_type_the_named_one_is_refined_with_its_own_view() {
    let g = pipeline_fed("spine");
    let Some(given) = outputs(&g) else { return };
    let refined = given_type(&g);
    let name = numbered_effect(&g);
    // The second copy's outputs: of the type refined, halved.
    let others: Vec<Output> = given.iter().map(|o| if o.ty == refined { halved(o) } else { o.clone() }).collect();
    let (first_view, other_view) = (view_at(&g, 1), view_at(&g, 3));
    let both = twice(&g);
    let mut all = given.clone();
    all.extend(others.iter().map(|o| Output { name: second(&o.name), ..o.clone() }));
    let second_view = (second(&other_view.0), other_view.1.clone(), other_view.2.clone());
    let views = [first_view.clone(), second_view];
    let alone = |outputs: &[Output], seen: &(String, InputElement, Vec<u32>)| {
        Chain::new(numbered::library(), vec![Effect::new(name, &[])]).run_once(&g, outputs, std::slice::from_ref(seen)).unwrap().words
    };
    let shown = &given.iter().find(|o| o.ty == refined).unwrap().name;
    let mut ran = vec![];
    for (output, want) in [(shown.clone(), alone(&given, &first_view)), (second(shown), alone(&others, &other_view))] {
        let mut chain = Chain::new(numbered::library(), vec![Effect::new(name, &[])]).refining(Some(output.as_str()));
        let made = chain.run_once(&both, &all, &views).unwrap_or_else(|e| panic!("{name} on `{output}`: {e}"));
        assert_eq!(made.words, want, "{name} on `{output}`: not as on it and its view alone");
        ran.push(made.words);
    }
    assert_ne!(ran[0], ran[1], "{name}: the output named changes nothing");
    let chain = |output: Option<&str>| Chain::new(numbered::library(), vec![Effect::new(name, &[])]).refining(output);
    let several = chain(None).run_once(&both, &all, &views).unwrap_err();
    assert!(several.contains("several") && several.contains(&format!("`{shown}`")) && several.contains(&format!("`{}`", second(shown))), "{several}");
    let lacking = chain(Some("no_such_output")).run_once(&both, &all, &views).unwrap_err();
    assert!(lacking.contains("no output `no_such_output`"), "{lacking}");
    let other = all.iter().find(|o| o.ty != refined).map(|o| o.name.clone());
    if let Some(other) = other {
        let wrong = chain(Some(other.as_str())).run_once(&both, &all, &views).unwrap_err();
        assert!(wrong.contains(&format!("`{other}` is a")), "{wrong}");
    }
    let none: Vec<Output> = all.iter().filter(|o| o.ty != refined).cloned().collect();
    let missing = chain(None).run_once(&both, &none, &views).unwrap_err();
    assert!(missing.contains("no output") && !missing.contains("several"), "{missing}");
}

/// `g` with the chain of `effects`, closed by `closing`, refining `refines`, as its builder
/// inserts it; why, where it is refused.
fn appended(g: &BuiltPipeline, lib: &mr_core::Library, effects: &[Effect], closing: Option<&Effect>, refines: Option<&str>) -> Result<BuiltPipeline, String> {
    let chain = chain::Chain { effects: effects.to_vec(), closing: closing.cloned(), refines: refines.map(Into::into) };
    let made = Builder::of(g.clone(), lib.clone()).build(&Settings::default(), Some(&chain))?;
    made.unchained.map_or(Ok(made.pipeline), Err)
}

/// `effects` as nodes of `g` ([`appended`]), refining its only output of their type.
fn behind(g: &BuiltPipeline, lib: &mr_core::Library, effects: &[Effect]) -> BuiltPipeline {
    appended(g, lib, effects, None, None).unwrap_or_else(|e| panic!("{}: {e}", effects[0].node))
}

/// Options fusing and building nothing: many pipelines are compiled for a run or two.
fn unbuilt() -> Options {
    Options { fuse: false, ..Options::default() }
}

/// `runs` runs of `g` at [`SIZE`] given the whole view of the run numbered `run`, each
/// the words of its output `name`; `None` where its devices cannot be opened here.
fn run_whole(g: &BuiltPipeline, lib: &mr_core::Library, name: &str, one_run: u32, runs: usize) -> Option<Vec<Vec<u32>>> {
    let mut p = compiled(g, lib, unbuilt())?.unwrap_or_else(|e| panic!("{}", mr_core::compile::said(&e)));
    let (input, element, words) = view_at(g, one_run);
    p.set_input(&input, &element, words).unwrap();
    let words = |all: Vec<Output>| all.into_iter().find(|o| o.name == name).unwrap().words.to_vec();
    Some((0..runs).map(|_| words(mr_testing::FedRuns::outputs(&mut p).unwrap_or_else(|e| panic!("{e}")))).collect())
}

/// A pipeline's code built with a chain, by no program but its builder: the pipeline built holds
/// the effects, given its settings as without them, and compiled as any gives the picture refined
/// and the bare one beside it. With no chain asked for it is as its code builds it; a chain refused
/// leaves it so too, saying why.
#[test]
fn a_pipeline_is_built_with_a_chain_as_with_its_settings() {
    use mr_testing::planted::bare as planted;
    let builder = Builder::new(|settings| {
        let mut made = mr_parts::pipeline("spine").expect("shipped").assembled_with(settings)?;
        made.library.nodes_mut().push((planted::HALVED, mr_core::node_maker(planted::half)));
        Ok(made)
    });
    let settings = Settings::parse(["view.shift=0.5"]).unwrap();
    let of = |effects: Vec<Effect>| chain::Chain { effects, ..Default::default() };
    let build = |chain: Option<&chain::Chain>| builder.build(&settings, chain).unwrap();
    let alone = build(None);
    let made = build(Some(&of(vec![Effect::new(planted::HALVED, &[]); 2])));
    assert_eq!((&made.chained[..], &made.unchained), (&["half_1".to_string(), "half_2".into()][..], &None));
    assert_eq!(made.pipeline.inputs, alone.pipeline.inputs, "its settings");
    let run = |a: &mr_core::pipeline::Assembled| Some(outputs_at(&mut compiled(&a.pipeline, &a.library, unbuilt())?.unwrap(), SIZE).unwrap());
    let (Some(plain), Some(both)) = (run(&alone), run(&made)) else { return eprintln!("SKIPPED: no device opens") };
    assert_eq!(floats(&both[0]), floats(&plain[0]).iter().map(|c| c * 0.25).collect::<Vec<_>>());
    let last = both.last().unwrap();
    assert_eq!((&last.name, &last.words), (&bare(&plain[0].name), &plain[0].words));

    let refused = build(Some(&of(vec![Effect::new("no_such_node", &[])])));
    assert!(refused.unchained.unwrap().contains("`no_such_node`"));
    assert_eq!((refused.pipeline, refused.chained), (alone.pipeline, vec![]));
}

/// The picture and the effect behind it on the GPU, only the picture refined asked for: nothing
/// more is read back, or sent there, than by the pipeline alone asked for its picture, so
/// neither the bare picture nor the effect's inputs cross to the host. The effect stands on the
/// unit of what writes the picture, none said.
#[test]
fn an_effect_behind_a_picture_on_the_gpu_leaves_it_there() {
    use mr_testing::planted::bare as planted;
    let lib = planted::library();
    let g = pipeline_fed("plain walk.place=gpu prim.place=gpu shade.place=gpu");
    let shown = g.outputs[0].0.clone();
    let refined = behind(&g, &lib, &[Effect::new(planted::HALVED, &[]), Effect::new(planted::HALVED, &[])]);
    let gpu = g.instances.iter().find(|n| n.id == g.outputs[0].1.instance).unwrap().unit.clone();
    assert!(gpu.is_some());
    assert!(refined.instances[g.instances.len()..].iter().all(|n| n.unit == gpu), "{refined}");
    let run = |g: &BuiltPipeline| {
        let options = unbuilt();
        let mut p = mr_testing::fed(compiled(g, &lib, options)?.unwrap_or_else(|e| panic!("{}", mr_core::compile::said(&e))));
        p.compiled.want_outputs(Some(&[shown.as_str()])).unwrap();
        outputs_at(&mut p, SIZE).unwrap();
        // The view differs, so the picture is made again.
        p.compiled.set_input_field("view", "shift", 0.5).unwrap();
        let out = outputs_at(&mut p, SIZE).unwrap();
        assert_eq!(out.iter().map(|o| &o.name).collect::<Vec<_>>(), [&shown]);
        Some((out[0].clone(), [p.compiled.outputs_read(), p.compiled.downloaded(), p.compiled.uploaded()]))
    };
    let (Some((plain, alone)), Some((made, behind))) = (run(&g), run(&refined)) else {
        return eprintln!("SKIPPED: no device opens");
    };
    assert_eq!(floats(&made), floats(&plain).iter().map(|c| c * 0.25).collect::<Vec<_>>());
    assert_eq!(behind, alone, "values read back, bytes read back, bytes sent");
}

/// Every post effect refining what the spine gives, as a node behind it, gives in two runs what
/// its divided form does, a pipeline of its own run on the spine's outputs, within the rounding
/// bound its chain states; effects reading more than its colour and the view among them.
#[test]
fn each_post_effect_appended_is_its_divided_form() {
    let lib = numbered::library();
    let g = giving_more(&pipeline_fed("spine"));
    let Some(given) = outputs(&g) else { return };
    let (effects, viewed) = (fed_effects(&g), view(&g).1.ty);
    let besides = |c: &Node| c.inputs.iter().any(|i| i.ty != c.outputs[0].ty && i.category_name() != viewed);
    assert!(effects.iter().any(|(_, c)| besides(c)), "no effect reading more than its colour and the view");
    let mut differ = vec![];
    for (name, c) in effects {
        let (divided, bound) = chained(&g, &given, name).unwrap_or_else(|e| panic!("{name}: {e}"));
        let made = behind(&g, &lib, &[Effect::new(name, &[])]);
        let shown = &g.outputs[0].0;
        assert_eq!(made.outputs.last().unwrap(), &(bare(shown), g.outputs[0].1.clone()));
        let appended = run_whole(&made, &lib, shown, 1, 2).unwrap();
        let mut compared = mr_core::scoring::Compared::new(name, &c.outputs[0].stored_form().unwrap());
        for (a, b) in appended.iter().zip(&divided) {
            assert_eq!(a.len(), b.len(), "{name}");
            compared.add(a, b);
        }
        if compared.beyond(bound).next().is_some() {
            differ.push(format!("{name}: {:?}, bound {bound}", compared.kinds));
        }
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

/// The first effect refining the spine's picture that reads the view's number, which no node of
/// the spine reads, of the library with a planted one.
fn numbered_effect(g: &BuiltPipeline) -> &'static str {
    let numbers = mr_parts::view_numbers();
    let numbered = |p: &mr_core::Port| numbers.iter().any(|f| f.ty == p.ty && p.reads.iter().any(|r| r.0 == f.part));
    fed_effects(g).into_iter().find(|(_, c)| c.inputs.iter().any(numbered)).expect("an effect reading the view's number").0
}

/// An effect reading a part of the view no node of the pipeline reads is given it: the view of
/// the pipeline with it holds the view's number, that of the one without does not, and another
/// number is another picture.
#[test]
fn an_effect_reads_a_part_of_the_view_no_node_reads() {
    let lib = numbered::library();
    let g = pipeline_fed("spine");
    let effect = numbered_effect(&g);
    let made = behind(&g, &lib, &[Effect::new(effect, &[])]);
    let numbers = mr_parts::view_numbers();
    let holds = |g: &BuiltPipeline| {
        let p = compiled(g, &lib, unbuilt()).unwrap().unwrap();
        let element = p.input_element("view").unwrap();
        element.parts.iter().any(|p| numbers.iter().any(|f| f.part == p))
    };
    assert!(!holds(&g) && holds(&made), "{effect}");
    let at = |one_run: u32| run_whole(&made, &lib, &g.outputs[0].0, one_run, 1).unwrap();
    assert_ne!(at(1), at(3), "{effect}: the view's number changes nothing");
}

/// An effect given a unit it has no code for, or one the pipeline has not, is refused naming
/// it; one whose node has no code where the picture is written runs on the default unit, and
/// where it has none there either is refused naming that; given one it has code for, it is there.
#[test]
fn an_effect_is_on_a_unit_it_has_code_for_or_refused_by_name() {
    use mr_testing::planted::bare as planted;
    let mut lib = planted::library();
    let native = planted::found().apis.0;
    lib.nodes_mut().push(("hosted", mr_core::node_maker(move || {
        let mut c = planted::half();
        c.code.retain(|(api, _)| *api == native);
        c.functions.iter_mut().for_each(|f| f.apis.retain(|api| *api == native));
        c
    })));
    let mut g = pipeline_fed("plain shade.place=gpu");
    let gpu = g.topology.units[0].name.clone();
    let on = |g: &BuiltPipeline, effect: &str, place: Option<&str>| {
        appended(g, &lib, &[Effect { place: place.map(Into::into), ..Effect::new(effect, &[]) }], None, None)
    };
    let unit = |g: Result<BuiltPipeline, String>| g.unwrap().instances.pop().unwrap().unit;
    assert_eq!(unit(on(&g, planted::HALVED, None)), Some(gpu.clone()));
    assert_eq!(unit(on(&g, "hosted", None)), None);
    let refused = on(&g, "hosted", Some(&gpu)).unwrap_err();
    assert!(refused.contains("`hosted`") && refused.contains(&format!("unit `{gpu}`")), "{refused}");
    let lacking = on(&g, planted::HALVED, Some("nowhere")).unwrap_err();
    assert!(lacking.contains("unit `nowhere`"), "{lacking}");
    let host = lib.system().unwrap().1;
    g.topology.units.push(mr_core::UnitSpec::on("cores", &[host]));
    assert_eq!(unit(on(&g, planted::HALVED, Some("cores"))), Some("cores".into()));
    let of = |c: &str| places(&g, &lib, &lib.node(c).unwrap()).into_iter().map(String::from).collect::<Vec<_>>();
    assert_eq!((of(planted::HALVED), of("hosted")), (vec![gpu.clone(), "cores".into()], vec!["cores".to_string()]));
    g.topology.default = Some(gpu.clone());
    let refused = on(&g, "hosted", None).unwrap_err();
    assert!(refused.contains(&format!("unit `{gpu}`")), "{refused}");
}

/// The node instances of a chain are named by their node and which of it they are, whatever stands
/// around them, and take no name of the pipeline; a pipeline giving an output of the name the
/// bare picture takes is refused.
#[test]
fn the_nodes_of_a_chain_keep_their_names() {
    use mr_testing::planted::bare as planted;
    let lib = numbered::numbered_in(planted::library().into_library());
    let mut g = pipeline_fed("spine");
    let half = || Effect::new(planted::HALVED, &[]);
    let other = || Effect::new(numbered_effect(&pipeline_fed("spine")), &[]);
    let first = names(&g, &[half(), other(), half()]);
    assert_eq!([&first[0], &first[2]], ["half_1", "half_2"]);
    assert_eq!(names(&g, &[other(), half()]), [first[1].clone(), first[0].clone()]);
    mr_testing::instance_mut(&mut g, "cam").id = "half_1".into();
    let cam = |e: &mut mr_core::pipeline::End| if e.instance == "cam" { e.instance = "half_1".into() };
    g.edges.iter_mut().for_each(|e| (cam(&mut e.from), cam(&mut e.to)).1);
    let made = behind(&g, &lib, &[half()]);
    assert_eq!(made.instances.iter().filter(|n| n.id == "half_1").count(), 1);
    compiled(&made, &lib, unbuilt()).unwrap().unwrap_or_else(|e| panic!("{e:?}"));
    let end = g.outputs[0].1.to_string();
    let kept = bare(&g.outputs[0].0);
    mr_testing::show(&mut g, &kept, &end);
    let refused = appended(&g, &lib, &[half()], None, Some("image")).unwrap_err();
    assert!(refused.contains(&format!("`{kept}`")), "{refused}");
}

/// Effects put behind a running pipeline read more of its view than was read: the view given
/// whole before, somewhere else than the pipeline says, is the one of the first run with them,
/// not the pipeline's own.
#[test]
fn a_view_given_whole_stays_given_as_an_effect_reads_more_of_it() {
    let lib = numbered::library();
    let g = pipeline_fed("plain");
    let made = behind(&g, &lib, &[Effect::new(numbered_effect(&g), &[])]);
    let shown = &g.outputs[0].0;
    let options = Options { ..unbuilt() };
    let mut p = compiled(&g, &lib, options).unwrap().unwrap();
    let mut moved = g.clone();
    mr_testing::set_field(&mut moved, "view", "shift", Some(0.5));
    let (input, element, words) = view(&moved);
    assert_ne!(words, view(&g).2, "the view is where the pipeline says");
    p.set_input(&input, &element, words.clone()).unwrap();
    let one_run = |p: &mut mr_core::CompiledPipeline| mr_testing::FedRuns::outputs(p).unwrap_or_else(|e| panic!("{e}"));
    let before = one_run(&mut p);
    p.take_pipeline(&made);
    p.finish_builds();
    p.took_pipeline().unwrap().unwrap();
    let out = p.next_values().unwrap();
    let of = |name: &str| out.iter().find(|o| o.name == name).unwrap().words.clone();
    assert_eq!(of(&bare(shown)), before[0].words, "the picture from elsewhere");
    let mut fresh = compiled(&made, &lib, options).unwrap().unwrap();
    fresh.set_input(&input, &element, words).unwrap();
    let want = one_run(&mut fresh);
    assert_eq!(of(shown), want.iter().find(|o| o.name == *shown).unwrap().words);
}

/// The colours `picture`, `from` large, brought to [`SIZE`] by hand where each side of the one is a
/// whole number of times the other: the mean of the pixels a new one covers, or the one it lies in.
fn brought(picture: &[f32], from: [u32; 2]) -> Vec<f32> {
    let spans = [0, 1].map(|a| move |x: u32| {
        assert!(from[a].is_multiple_of(SIZE[a]) || SIZE[a].is_multiple_of(from[a]));
        let first = x * from[a] / SIZE[a];
        first..first + (from[a] / SIZE[a]).max(1)
    });
    let mut made = vec![];
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            for k in 0..3 {
                let met: Vec<f64> = spans[1](y).flat_map(|j| spans[0](x).map(move |i| (j * from[0] + i) * 3 + k)).map(|at| f64::from(picture[at as usize])).collect();
                made.push((met.iter().sum::<f64>() / met.len() as f64) as f32);
            }
        }
    }
    made
}

/// Two pictures of one size, alike within a millionth.
fn alike(made: &[f32], want: &[f32], what: &str) {
    assert_eq!(made.len(), want.len(), "{what}: the size");
    let off = made.iter().zip(want).position(|(a, b)| (a - b).abs() > 1e-6 * b.abs().max(1.0));
    assert_eq!(off.map(|k| (k, made[k], want[k])), None, "{what}");
}

/// A pipeline making its picture for a view half as wide and high as the one it is handed, or
/// twice, gives it at the size of the one handed in: each pixel the one it lies in, or the mean of
/// its four samples; the picture as made stays beside it, and is the one the pipeline gives for
/// a view of that size. So it is with no effect in the chain, the step being always there.
#[test]
fn a_picture_of_another_size_comes_out_at_the_views() {
    let plain = pipeline_fed("spine");
    let shown = &plain.outputs[0].0;
    for (by, from) in [(0.5, SIZE.map(|n| n / 2)), (2.0, SIZE.map(|n| n * 2))] {
        let (lib, g) = scaled(&plain, by);
        let made = appended(&g, &lib, &[], None, None).unwrap();
        assert_eq!(made.instances.len(), g.instances.len() + 1, "one step");
        let Some(picture) = run_whole(&made, &lib, shown, 1, 1) else { return };
        let samples = run_whole(&made, &lib, &bare(shown), 1, 1).unwrap();
        let mut p = compiled(&plain, &lib, unbuilt()).unwrap().unwrap();
        assert_eq!(samples[0], outputs_at(&mut p, from).unwrap()[0].words.to_vec(), "{by}: not the picture of that size");
        let [picture, samples] = [&picture[0], &samples[0]].map(|w| w.iter().map(|w| f32::from_bits(*w)).collect::<Vec<_>>());
        assert!(samples.iter().any(|c| *c != samples[0]), "a picture of one colour shows nothing");
        alike(&picture, &brought(&samples, from), &format!("{by} times the view's size"));
    }
}

/// A picture over the view handed in has its size: no node is added for it, so its words are those
/// of the pipeline alone, and behind effects those of the effects alone.
#[test]
fn at_the_views_size_no_step_is_added() {
    use mr_testing::planted::bare as planted;
    let lib = planted::library();
    let g = pipeline_fed("spine");
    assert_eq!(appended(&g, &lib, &[], None, None).unwrap(), g);
    let made = behind(&g, &lib, &[Effect::new(planted::HALVED, &[])]);
    assert_eq!(made.instances.len(), g.instances.len() + 1);
}

/// The effects before the step work on the picture as made: each reads the view it was made for,
/// the step alone the one handed in; and an output over the grid of another view is given to none
/// of them, the type refused by name.
#[test]
fn effects_work_on_the_picture_as_made() {
    use mr_testing::planted::bare as planted;
    let plain = pipeline_fed("plain");
    let shown = &plain.outputs[0].0;
    let (mut lib, g) = scaled(&plain, 0.5);
    lib.nodes_mut().push((planted::HALVED, mr_core::node_maker(planted::half)));
    let made = behind(&g, &lib, &[Effect::new(planted::HALVED, &[])]);
    let step = made.instances.last().unwrap();
    let read = |instance: &str| made.edges.iter().filter(|e| e.to.instance == instance).map(|e| e.from.instance.clone()).collect::<Vec<_>>();
    let ids = &names(&g, &[Effect::new(planted::HALVED, &[])])[0];
    assert!(read(ids).contains(&SCALED.to_string()) && !read(ids).contains(&"view".to_string()), "{made}");
    assert!(["view", SCALED, ids].iter().all(|n| read(&step.id).contains(&n.to_string())), "{made}");
    let Some(picture) = run_whole(&made, &lib, shown, 1, 1) else { return };
    let samples = run_whole(&made, &lib, &bare(shown), 1, 1).unwrap();
    let [picture, samples] = [&picture[0], &samples[0]].map(|w| w.iter().map(|w| f32::from_bits(*w)).collect::<Vec<_>>());
    let half: Vec<f32> = samples.iter().map(|c| c * 0.5).collect();
    alike(&picture, &brought(&half, SIZE.map(|n| n / 2)), "halved, then brought to the view's size");

    // The hits of a second query, over the view handed in, are given besides.
    let rays = mr_testing::rays(&plain).clone();
    let mut more = g.clone();
    more.instances.push(mr_core::pipeline::InstanceSpec { id: "whole".into(), ..rays.clone() });
    more.edges.extend(plain.edges.iter().filter(|e| e.to.instance == rays.id).map(|e| {
        let mut e = e.clone();
        e.to.instance = "whole".into();
        e
    }));
    let hits = lib.node(&rays.node).unwrap().outputs[0].clone();
    let (name, _) = fed_effects(&giving_more(&plain)).into_iter().find(|(_, c)| c.inputs.iter().any(|i| i.typed() == hits.typed())).expect("an effect reading hits");
    let giving = |instance: &str| {
        let mut g = more.clone();
        mr_testing::show(&mut g, "more", &format!("{instance}.{}", hits.name));
        appended(&g, &lib, &[Effect::new(name, &[])], None, None)
    };
    giving(&rays.id).unwrap_or_else(|e| panic!("{name}, given hits of the picture's size: {e}"));
    let refused = giving("whole").unwrap_err();
    assert!(refused.contains(&format!("needs a `{}`, which nothing given is", hits.category_name())), "{refused}");
}

/// Any node declaring that it brings a picture from one view's size to another's closes the
/// chain where chosen; one that does not is refused by name. Of two pictures of another size and no
/// effect, the one named is brought to the view's, and none named they are both named.
#[test]
fn the_step_is_chosen_among_those_declaring_it() {
    let plain = pipeline_fed("spine");
    let (mut lib, mut g) = scaled(&plain, 0.5);
    let first = closing(&lib)[0];
    let make = lib.listed(first).unwrap().1.clone();
    lib.nodes_mut().push(("another", make));
    assert_eq!(closing(&lib).last(), Some(&"another"));
    let node = |g: &BuiltPipeline| g.instances.last().unwrap().node.clone();
    assert_eq!(node(&appended(&g, &lib, &[], None, None).unwrap()), first);
    assert_eq!(node(&appended(&g, &lib, &[], Some(&Effect::new("another", &[])), None).unwrap()), "another");
    let wrong = effect_where(curve);
    let refused = appended(&g, &lib, &[], Some(&Effect::new(&wrong, &[])), None).unwrap_err();
    assert!(refused.contains(&format!("`{wrong}`")), "{refused}");

    let end = g.outputs[0].1.to_string();
    mr_testing::show(&mut g, "again", &end);
    let several = appended(&g, &lib, &[], None, None).unwrap_err();
    assert!(several.contains(&format!("`{}`", g.outputs[0].0)) && several.contains("`again`"), "{several}");
    let made = appended(&g, &lib, &[], None, Some("again")).unwrap();
    assert_eq!(made.outputs[0], g.outputs[0]);
    assert_eq!(made.outputs.last().unwrap().0, bare("again"));
}
