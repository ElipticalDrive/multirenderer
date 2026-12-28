//! Splitting: a node on a work group runs on every unit of it, each over a piece of what it
//! reads, a `split` going in and a `join` coming out; the values are those of the pipeline
//! unsplit, bit for bit, on the free schedule and the deterministic one. Shipped pipelines with
//! their last stage split over groups of two and three; a reader of its neighbours, reading
//! across the pieces' borders; two stages on one group, the second reading the first's pieces; a
//! split fed asynchronously, a joined value observed, a knob set while it runs. What is not
//! split, and what mixes pieces and whole values, is refused, saying why. A node over a grid
//! reading nothing in pieces stands on a group as well, its own grid giving the pieces. (A batch
//! of rays, the other type splitting, is held to the same beside its type.)
//!
//! A node over items scattering on a work group of two and of three (planted sums of whole
//! numbers and of floats, a unique scatter, a nearest-wins one) gives the grid it gives on one
//! unit: each member writes the grid whole and the grids join by the scatter's combine, the
//! nearest by the keys the members hand; so does a shipped raster. An ordered combine there
//! is refused by name, and so is a grid whose extent is read in pieces. An item keeps its index
//! in the whole set, and the set's count, on whichever member it runs.
use mr_core::pipeline::{NodeInstance, Part, Placed, Pipeline, Unit};
use mr_core::{
    Role as _, Access, Cells, Combine, Node, Domain, DynInstance, FnDecl, BuiltPipeline, InputRole, Io,
    Library, Options, OutputRole, CompiledPipeline, Read, Write, Why, Invalid,
};
use mr_testing::{built, end, run_stored, pipeline, link, instance_of};
use mr_core::pipeline::generic::{Join, Split};
use mr_parts::parts::{FaceHits, Tone, ViewCamera, ViewTiles};

mr_core::roles! { in { r#in, size, view, colour } out { out, size, count, weight, mark, colour, pieces } }

mr_core::parts! {
    Planted {
        Moved = "moved", Seeds = "seeds", OverUnsplit = "over_unsplit", Crashing = "crashing",
        Numbered = "numbered", Unsplit = "unsplit", Once = "once", ItemsOrdered = "items_ordered",
        ItemsSum = "items_sum", ItemsNearest = "items_nearest", ItemsUnkeyed = "items_unkeyed",
        ItemsMark = "items_mark",
    }
}

/// The device slot the system itself runs on.
const HOST: &str = "cpu";
const SIZE: [u32; 2] = [48, 31];

/// A work group `all` of `n` units of one core each (`u0`..), created in `s`.
fn all(s: &Pipeline, n: usize) -> Unit<'_> {
    let units: Vec<_> = (0..n).map(|k| s.unit(&[HOST]).cores(1).named(&format!("u{k}"))).collect();
    s.work_group(&units).named("all")
}

/// `g` with node instance `instance` on a work group of `n` units, its output `out` joined after
/// it, for every reader; what it reads, read whole.
fn grouped(g: &BuiltPipeline, instance: &str, out: &str, n: usize) -> BuiltPipeline {
    let mut g = g.clone();
    g.topology.units.extend(built(|s| { all(s, n); }).topology.units);
    mr_testing::instance_mut(&mut g, instance).unit = Some("all".into());
    let from = end(&format!("{instance}.{out}"));
    let joined = end("joined.whole");
    g.edges.iter_mut().filter(|e| e.from == from).for_each(|e| e.from = joined.clone());
    g.outputs.iter_mut().filter(|o| o.1 == from).for_each(|o| o.1 = joined.clone());
    g.instances.push(instance_of("joined", "join"));
    g.edges.push(link(&from.to_string(), "joined.pieces"));
    g
}

/// `g` with node instance `instance` on a work group of `n` units: what it reads by `port` split
/// before it, its output `out` joined after it, for every reader.
fn split(g: &BuiltPipeline, instance: &str, port: &str, out: &str, n: usize) -> BuiltPipeline {
    let mut g = grouped(g, instance, out, n);
    let to = end(&format!("{instance}.{port}"));
    let read = g.edges.iter_mut().find(|e| e.to == to).expect("the port is bound");
    let whole = std::mem::replace(&mut read.from, end("cut.pieces"));
    g.instances.push(instance_of("cut", "split"));
    g.edges.push(link(&whole.to_string(), "cut.whole"));
    g
}

/// What an effect gives, by its node.
fn gives(node: &str) -> &'static str {
    mr_parts::library().node(node).expect("in the library").outputs[0].name
}

/// `g` with `node` reading the colour its output shows and shown in its place.
fn then(g: &BuiltPipeline, node: &str) -> BuiltPipeline {
    let mut g = g.clone();
    let view = mr_testing::input_of(&g, "camera data").to_string();
    let shown = std::mem::replace(&mut g.outputs[0].1, end(&format!("after.{}", gives(node))));
    g.instances.push(instance_of("after", node));
    g.edges.extend([link(&shown.to_string(), "after.colour"), link(&format!("{view}.value"), "after.view")]);
    g
}

fn made(g: &BuiltPipeline, lib: &Library, deterministic: bool) -> CompiledPipeline {
    let options = Options { deterministic, ..Options::default() };
    CompiledPipeline::compile_with(g, lib, options).unwrap_or_else(|e| panic!("{e:?}\n{g}"))
}

/// The outputs of three runs, each of another size than the one before, so that nothing is
/// skipped as unchanged, and what ran where in them, the world there before.
fn runs(p: CompiledPipeline) -> (Vec<Vec<u32>>, Vec<mr_core::RanOn>) {
    let mut p = mr_testing::running(p);
    run_stored(&mut p, [16, 12]).unwrap_or_else(|f| panic!("{f}"));
    let before = p.ran_on();
    let words = [SIZE, [33, 14], [40, 25]].into_iter().flat_map(|s| run_stored(&mut p, s).unwrap_or_else(|f| panic!("{f}"))).map(|o| o.1.to_vec()).collect();
    let mut ran = p.ran_on();
    for (now, was) in ran.iter_mut().filter_map(|r| before.iter().find(|b| b.units == r.units).map(|b| (r, b))) {
        now.calls.iter_mut().for_each(|c| c.1 -= was.calls.iter().find(|w| w.0 == c.0).map_or(0, |w| w.1));
    }
    (words, ran)
}

/// Holds `g`, a pipeline whose `instance` is on a work group of `n`, to the values of `whole`, on
/// both schedules: each unit ran its share once a run, on its one core, and the join ran.
fn same(name: &str, whole: &BuiltPipeline, g: &BuiltPipeline, instance: &str, n: usize) {
    let lib = mr_parts::library();
    let want = runs(made(whole, &lib, false)).0;
    assert!(want.iter().all(|w| w.iter().any(|&x| x != w[0])), "{name}: nothing to see");
    for deterministic in [false, true] {
        let (words, ran) = runs(made(g, &lib, deterministic));
        assert!(words == want, "{name} over {n} units, deterministic {deterministic}: other values");
        for k in 0..n {
            let unit = ran.iter().find(|r| r.units == [format!("u{k}")]).unwrap_or_else(|| panic!("{ran:?}"));
            assert!(unit.calls.contains(&(instance.into(), 3)), "{name}: {ran:?}");
            assert_eq!(unit.at_once, usize::from(!deterministic), "{name}: {ran:?}");
        }
    }
}

#[test]
fn a_shipped_pipeline_split_over_a_work_group_gives_its_values() {
    for name in ["spine", "spine-mesh", "textured"] {
        let g = pipeline(name);
        let shade = mr_testing::shown(&g).id.clone();
        for n in [2, 3] {
            same(name, &g, &split(&g, &shade, "hits", "colour", n), &shade, n);
        }
    }
}

#[test]
fn a_reader_of_its_neighbours_reads_across_the_borders_of_pieces() {
    let g = then(&pipeline("spine"), "edge_outline");
    // As many pieces as rows, nearly: every window crosses borders.
    for n in [2, 3, 16] {
        same("edge_outline", &g, &split(&g, "after", "colour", gives("edge_outline"), n), "after", n);
    }
}

/// A node over a grid reading nothing in pieces is given its pieces by its own grid's size, as
/// its output's type divides it: the primary rays, sized by the view, and what reads its
/// neighbours, the colour read whole.
#[test]
fn a_grid_node_reading_nothing_in_pieces_stands_on_a_work_group() {
    let g = pipeline("spine");
    let prim = mr_testing::feeders(&g, "shade").iter().find(|n| n.node == "primary").expect("fed").id.clone();
    for n in [2, 3] {
        same("primary", &g, &grouped(&g, &prim, "hits", n), &prim, n);
    }
    let g = then(&g, "edge_outline");
    for n in [2, 3, 16] {
        same("edge_outline", &g, &grouped(&g, "after", gives("edge_outline"), n), "after", n);
    }
}

/// The shading and what reads its neighbours on one work group: the second reads the first's
/// pieces, no join between.
#[test]
fn a_node_reads_the_pieces_its_own_work_group_wrote() {
    let g = then(&pipeline("spine"), "edge_outline");
    let shade = mr_testing::feeders(&g, "after").iter().find(|n| !n.node.is_empty()).expect("fed").id.clone();
    let mut both = split(&g, &shade, "hits", "colour", 3);
    mr_testing::instance_mut(&mut both, "after").unit = Some("all".into());
    // The join stands after the last.
    both.edges.retain(|e| e.from != end("joined.whole") && e.to != end("joined.pieces"));
    both.edges.extend([link(&format!("{shade}.colour"), "after.colour"), link(&format!("after.{}", gives("edge_outline")), "joined.pieces")]);
    both.outputs[0].1 = end("joined.whole");
    same("both", &g, &both, "after", 3);
    same("both", &g, &both, &shade, 3);
}

/// `g` (a pipeline ending in `after`) with its shading split over a work group of two and `after`
/// split again after the join, over the group `second`: `all` itself, or another of its members.
fn in_series(g: &BuiltPipeline, second: &str) -> BuiltPipeline {
    let shade = mr_testing::feeders(g, "after").iter().find(|n| !n.node.is_empty()).expect("fed").id.clone();
    let mut two = split(g, &shade, "hits", "colour", 2);
    if second != "all" {
        let again = mr_core::UnitSpec { name: second.into(), ..two.topology.unit("all").expect("the group").clone() };
        two.topology.units.push(again);
    }
    let out = two.outputs[0].1.clone();
    mr_testing::edge_mut(&mut two, "joined.whole", "after.colour").from = end("cut2.pieces");
    two.outputs[0].1 = end("joined2.whole");
    two.instances.extend([instance_of("cut2", "split"), instance_of("joined2", "join")]);
    two.edges.extend([link("joined.whole", "cut2.whole"), link(&out.to_string(), "joined2.pieces")]);
    mr_testing::instance_mut(&mut two, "after").unit = Some(second.into());
    two
}

/// Two stages split in series over the same units, a join and a split between, on one work group
/// or on two of the same members: each join is the one of its own split, and the values are
/// those of the pipeline unsplit.
#[test]
fn two_stages_split_in_series_over_the_same_units_give_the_values_unsplit() {
    let g = then(&pipeline("spine"), "edge_outline");
    let shade = mr_testing::feeders(&g, "after").iter().find(|n| !n.node.is_empty()).expect("fed").id.clone();
    for second in ["all", "again"] {
        let two = in_series(&g, second);
        same(second, &g, &two, "after", 2);
        same(second, &g, &two, &shade, 2);
    }
}

/// A split given what its own join gives: no type is known for either, and the edge closing the
/// circle is refused by name.
#[test]
fn a_split_reading_its_own_join_is_refused_naming_the_edge_closing_the_circle() {
    let circle = built(|s| {
        let cut = s.add(Split).named("cut");
        let lined = s.add(Tone::EdgeOutline).named("lined").within(all(s, 2));
        lined.colour(cut.pieces);
        lined.view(s.input("camera data").named("view"));
        let joined = s.add(Join).named("joined");
        joined.pieces(lined.colour);
        cut.whole(joined.whole);
        s.output(joined.whole).named("o");
    });
    let said = said(&circle, &mr_parts::library());
    let closes = |e: &Invalid| *e == (Why::Cycle, "joined.whole -> cut.whole") && e.reason.contains("`cut`, `joined`");
    assert!(said.iter().any(closes), "{said:?}");
}

/// Pieces divided and joined on units of their own, the edges into and out of the group
/// observed: every value the pipeline unsplit gives, and the parts run where they are put.
#[test]
fn split_and_join_are_placed_and_observed_as_any_part() {
    let g = pipeline("spine");
    let shade = mr_testing::shown(&g).id.clone();
    let mut cut = split(&g, &shade, "hits", "colour", 2);
    cut.topology.units.extend(built(|s| { s.unit(&[HOST]).cores(1).named("ends"); }).topology.units);
    for id in ["cut", "joined"] {
        mr_testing::instance_mut(&mut cut, id).unit = Some("ends".into());
    }
    let (_, ran) = runs(made(&cut, &mr_parts::library(), false));
    let ends = ran.iter().find(|r| r.units == ["ends"]).expect("they ran");
    assert_eq!(ends.calls, [("cut".to_string(), 3), ("joined".to_string(), 3)]);
    same("placed", &g, &cut, &shade, 2);
    mr_testing::edge_mut(&mut cut, &format!("{shade}.colour"), "joined.pieces").observe = Some("seen".into());
    let mut p = mr_testing::running(made(&cut, &mr_parts::library(), false));
    let out = run_stored(&mut p, SIZE).unwrap();
    assert_eq!(out.len(), 2);
    assert!(out[0].1 == out[1].1, "the value observed is the one joined");
}

/// A split hands on the parts its readers read, not every part the value's writer gives another
/// reader: hits of the run before, of another size than the shading's grid, are fitted to it
/// as the edge past the split holds them, though an output holds them whole.
#[test]
fn a_split_hands_on_the_parts_its_readers_read() {
    let mut g = pipeline("spine");
    let view = mr_testing::input_of(&g, "camera data").to_string();
    mr_testing::edge_mut(&mut g, &format!("{view}.value"), "prim.view").timing = mr_core::pipeline::Timing::Late;
    let cut = split(&g, "shade", "hits", "colour", 2);
    let words = |mut g: BuiltPipeline| {
        mr_testing::show(&mut g, "hits", "prim.hits");
        runs(made(&g, &mr_parts::library(), false)).0
    };
    let (whole, cut) = (words(g), words(cut));
    assert!(whole[4].iter().any(|&w| w != whole[4][0]), "nothing to see");
    assert!(whole == cut, "other values split");
}

/// A type stating its split by its stored form alone: its pieces are runs of whole elements and
/// join back, the memory handed for it taken by the form; a pipeline whose fields all split so
/// gives its values.
#[test]
fn a_type_splits_by_its_stored_form() {
    let by_form = |p: &mr_core::Port| mr_core::Port { splittings: vec![], ..p.clone() }.splits_as_stored(mr_core::Across::Anywhere);
    let tiles = by_form(&mr_parts::library().node("screen_tiles").unwrap().outputs[0]);
    let (form, split) = (tiles.stored.unwrap(), tiles.splitting().unwrap());
    let words: Vec<u32> = (0..20).collect();
    let whole = (form.download)(&words, None, form.held);
    let shares = split.shares([5, 1], 2).unwrap();
    assert_eq!((split.count(&whole), &shares[..]), (5, &[Cells::from(0..2), Cells::from(2..5)][..]));
    let pieces: Vec<_> = shares.into_iter().map(|cells| (cells.clone(), split.piece(&whole, &cells))).collect();
    assert_eq!((form.upload)(&pieces[1].1), words[8..]);
    let last = split.same(&whole);
    assert_eq!((form.upload)(&split.join(pieces, Some(last))), words);

    let mut lib = mr_parts::library();
    let g = then(&pipeline("spine"), "edge_outline");
    for (_, make) in lib.nodes_mut().iter_mut().filter(|c| c.0 == "edge_outline") {
        let mut c = make();
        c.inputs[0] = by_form(&c.inputs[0]);
        c.outputs[0] = by_form(&c.outputs[0]);
        *make = mr_core::node_maker(move || c.clone());
    }
    let want = runs(made(&g, &lib, false)).0;
    for deterministic in [false, true] {
        let cut = self::split(&g, "after", "colour", gives("edge_outline"), 3);
        assert!(runs(made(&cut, &lib, deterministic)).0 == want, "deterministic {deterministic}: other values");
    }
}

/// Whichever way of the type of what it reads a split divides by, the values are those unsplit:
/// the shading's rows dealt out in turn, on two units, on three and on more than the machine may
/// have cores.
#[test]
fn a_pipeline_split_by_an_algorithm_it_names_gives_its_values() {
    let g = pipeline("spine");
    let shade = mr_testing::shown(&g).id.clone();
    for n in [2, 3, 16] {
        let mut cut = split(&g, &shade, "hits", "colour", n);
        mr_testing::instance_mut(&mut cut, "cut").by = Some("interleaved".into());
        same("spine", &g, &cut, &shade, n);
    }
}

/// Each item of its input with every word one more, by the stored form of the list's type.
struct Moved(mr_core::Stored);

impl DynInstance for Moved {
    fn call(&mut self, _: usize, io: &mut Io) {
        let words: Vec<u32> = (self.0.upload)(io.read_value(In::r#in).expect("bound")).iter().map(|w| w + 1).collect();
        io.write_value(Out::out, (self.0.download)(&words, None, self.0.held));
    }
}

/// A list divides over a work group: a node over the tiles of an image, planted, is given its
/// member's run of them, and what the members write joins into the list it gives whole.
#[test]
fn a_node_over_a_list_split_over_a_group_gives_its_values() {
    let mut lib = mr_parts::library();
    let tiles = lib.node("screen_tiles").unwrap().outputs[0].clone();
    let form = tiles.stored.expect("a stored form");
    let moved = Node {
        inputs: vec![mr_core::Port { name: "in", ..tiles.clone() }],
        outputs: vec![mr_core::Port { name: "out", ..tiles }],
        functions: vec![FnDecl {
            reads: vec![Read::Input { input: 0, how: Access::AtOwn }],
            writes: vec![Write::Output { port: 0, how: mr_core::Out::One }],
            apis: vec![apis().0],
            ..FnDecl::new("f", Domain::Items { input: 0 })
        }],
        doc: "Planted.",
        ..Node::new(mr_core::instance_maker(move |_| Box::new(Moved(form))))
    };
    lib.nodes_mut().push((Planted::Moved.name(), mr_core::node_maker(move || moved.clone())));
    let whole = mr_testing::built_in(&lib, |s| {
        let from = s.add(ViewTiles::ScreenTiles).knob("size", 8);
        from.view(s.input("camera data").named("view"));
        let moved = s.add(Planted::Moved).named("moved");
        moved.read(In::r#in, from.tiles);
        s.output(moved.out(Out::out)).named("o");
    });
    let want = runs(made(&whole, &lib, false)).0;
    assert!(want.iter().all(|w| w.len() > 4), "one tile: nothing to split");
    for n in [2, 3] {
        let (words, ran) = runs(made(&split(&whole, "moved", "in", "out", n), &lib, false));
        assert!(words == want, "over {n} units: other values");
        assert_eq!(ran.iter().filter(|r| r.calls.contains(&("moved".into(), 3))).count(), n, "{ran:?}");
    }
}

/// A knob set while the pipeline runs reaches every member.
#[test]
fn a_knob_set_reaches_every_member_of_the_group() {
    let g = then(&pipeline("spine"), "edge_outline");
    let gave = |g: &BuiltPipeline| {
        let mut p = mr_testing::running(made(g, &mr_parts::library(), false));
        let before = run_stored(&mut p, SIZE).unwrap()[0].1.to_vec();
        p.set_knob("after", "strength", 0.0).unwrap();
        (before, run_stored(&mut p, SIZE).unwrap()[0].1.to_vec())
    };
    let whole = gave(&g);
    assert!(whole.0 != whole.1, "the knob changes nothing");
    assert!(gave(&split(&g, "after", "colour", gives("edge_outline"), 3)) == whole);
}

/// The members' runs start no thread of their own: over many runs each unit's one core has one
/// thread at most (threads are called as their units; Linux: `/proc/self/task/*/comm`).
#[cfg(target_os = "linux")]
#[test]
fn the_members_run_on_the_threads_of_their_units() {
    let g = then(&pipeline("spine"), "edge_outline");
    let mut cut = split(&g, "after", "colour", gives("edge_outline"), 3);
    // Names no other test's units have.
    for u in &mut cut.topology.units {
        u.members.iter_mut().for_each(|m| *m = format!("member-{m}"));
        if !u.is_group() {
            u.name = format!("member-{}", u.name);
        }
    }
    let mut p = mr_testing::running(made(&cut, &mr_parts::library(), false));
    let of_a_member = |t: &std::fs::DirEntry| std::fs::read_to_string(t.path().join("comm")).is_ok_and(|c| c.starts_with("member-"));
    let mut threads = std::collections::HashSet::new();
    for k in 0..12 {
        run_stored(&mut p, [SIZE[0] + k, SIZE[1]]).unwrap();
        let alive = std::fs::read_dir("/proc/self/task").expect("the process's threads").flatten();
        threads.extend(alive.filter(of_a_member).map(|t| t.file_name()));
    }
    assert!((1..=3).contains(&threads.len()), "{} threads over twelve runs on three units", threads.len());
}

/// Crashes when called.
struct Faulty;

impl DynInstance for Faulty {
    fn call(&mut self, _: usize, _: &mut Io) {
        panic!("planted crash of a member");
    }
}

/// The library with a node crashing, one taking and giving a type stating no split
/// and one doing work once a run.
fn library() -> Library {
    let mut lib = mr_parts::library();
    let (colour, view) = {
        let c = lib.node("edge_outline").unwrap();
        (c.inputs[0].clone(), (c.inputs[1].clone(), c.functions[0].domain))
    };
    let unsplit = words("", false);
    let port = |p: &mr_core::Port, name| mr_core::Port { name, ..p.clone() };
    let planted = |of: &mr_core::Port, how: Access, domain: Domain| {
        let inputs = vec![port(of, "in"), view.0.clone()];
        let outputs = vec![port(of, "out").carries(In::r#in)];
        let declared = Node {
            inputs,
            outputs,
            functions: vec![FnDecl {
                reads: vec![In::r#in.read(how)],
                writes: vec![Out::out.write(mr_core::Out::One)],
                apis: vec!["scalar"],
                ..FnDecl::new("f", domain)
            }],
            doc: "Planted.",
            ..Node::new(mr_core::instance_maker(|_| Box::new(Faulty)))
        };
        mr_core::node_maker(move || declared.clone())
    };
    let made = [
        (Planted::Seeds.name(), mr_core::node_maker(seeds)),
        (Planted::ItemsSum.name(), mr_core::node_maker(items_sum)),
        (Planted::ItemsOrdered.name(), mr_core::node_maker(items_ordered)),
        ("items_mark", mr_core::node_maker(items_mark)),
        (Planted::Numbered.name(), mr_core::node_maker(numbered)),
        (Planted::ItemsNearest.name(), mr_core::node_maker(items_nearest)),
        (Planted::ItemsUnkeyed.name(), mr_core::node_maker(items_unkeyed)),
        ("crashing", planted(&colour, Access::AtOwn, view.1)),
        ("unsplit", planted(&unsplit, Access::AtOwn, In::r#in.items())),
        ("once", planted(&colour, Access::AtAny, Domain::Once)),
        ("over_unsplit", planted(&unsplit, Access::AtAny, view.1)),
    ];
    lib.nodes_mut().extend(made);
    lib
}

#[test]
fn a_member_crashing_fails_the_run_naming_the_node() {
    let g = {
        let mut g = pipeline("spine");
        let shown = std::mem::replace(&mut g.outputs[0].1, end("bad.out"));
        g.instances.push(instance_of("bad", "crashing"));
        let view = mr_testing::input_of(&g, "camera data").to_string();
        g.edges.extend([link(&shown.to_string(), "bad.in"), link(&format!("{view}.value"), "bad.view")]);
        split(&g, "bad", "in", "out", 2)
    };
    for deterministic in [false, true] {
        let mut p = mr_testing::running(made(&g, &library(), deterministic));
        let f = run_stored(&mut p, SIZE).expect_err("a member crashed");
        assert_eq!(f.at, "bad.f");
        assert!(f.reason == "panicked: planted crash of a member", "{f}");
    }
}

/// Every refusal of `g`, no code of it made.
fn said(g: &BuiltPipeline, lib: &Library) -> Vec<Invalid> {
    CompiledPipeline::refused(g, lib, Options::default())
}

/// What a pipeline states, the kind and the place of its refusal, and what that names.
type Case<'a> = (&'a dyn Fn(&Pipeline), Why, &'a str, &'a str);

#[test]
fn what_is_not_split_is_refused_saying_why() {
    let lib = library();
    let refused = |state: &dyn Fn(&Pipeline)| said(&mr_testing::built_in(&lib, state), &lib);
    // The run's colours, one for each of its cells.
    fn given(s: &Pipeline) -> NodeInstance<'_> {
        let lined = s.add(Tone::EdgeOutline).named("lined");
        lined.colour(s.input("field of colours").named("colour"));
        lined.view(s.input("camera data").named("view"));
        lined.instance()
    }
    /// A `node` on the group reading `from` by `port`, split before it.
    fn on<'s>(s: &'s Pipeline, node: impl Part, port: In, from: mr_core::pipeline::Output<'s>) -> NodeInstance<'s> {
        let instance = s.add(node).instance().named("n").within(all(s, 2));
        let cut = s.add(Split).named("cut");
        cut.whole(from);
        instance.read(port, cut.pieces);
        instance.read(In::view, s.input("camera data").named("size"));
        instance
    }
    fn joined(s: &Pipeline, instance: NodeInstance, given: Out) {
        let join = s.add(Join).named("joined");
        join.pieces(instance.out(given));
        s.output(join.whole).named("o");
    }
    assert!(refused(&|s| joined(s, on(s, Tone::EdgeOutline, In::colour, given(s).out(Out::colour)), Out::colour)).is_empty());
    let whole = |s: &Pipeline| {
        let instance = s.add(Tone::EdgeOutline).named("n").within(all(s, 2));
        instance.colour(given(s).out(Out::colour));
        instance.view(s.input("camera data").named("size"));
        joined(s, instance.instance(), Out::colour);
    };
    assert!(refused(&whole).is_empty());
    let cases: [Case; 13] = [
        (
            &|s| joined(s, on(s, Planted::Unsplit, In::r#in, s.add(Planted::Seeds).out(Out::size)), Out::out),
            Why::TypeMismatch, "cut", "`Vec<u32>`",
        ),
        (
            &|s| joined(s, on(s, Planted::Once, In::r#in, given(s).out(Out::colour)), Out::out),
            Why::Unfit, "n", "`f`",
        ),
        (&|s| { s.output(on(s, Tone::EdgeOutline, In::colour, given(s).out(Out::colour)).out(Out::colour)).named("o"); }, Why::TypeMismatch, "o", "put a `join` between"),
        (
            &|s| {
                let after = s.add(Tone::EdgeOutline).named("after");
                after.colour(on(s, Tone::EdgeOutline, In::colour, given(s).out(Out::colour)).out(Out::colour));
                after.view(s.input("camera data").named("v"));
                s.output(after.colour).named("o");
            },
            Why::TypeMismatch, "n.colour -> after.colour", "put a `join` between",
        ),
        (
            &|s| {
                let instance = s.add(Planted::OverUnsplit).named("n").within(all(s, 2));
                instance.read(In::r#in, s.add(Planted::Seeds).out(Out::size));
                instance.read(In::view, s.input("camera data").named("size"));
                joined(s, instance, Out::out);
            },
            Why::Unfit, "n", "`Vec<u32>`",
        ),
        (
            &|s| {
                let instance = s.add(Planted::Crashing).named("n").within(all(s, 2));
                instance.read(In::r#in, given(s).out(Out::colour));
                instance.read(In::view, s.input("camera data").named("size"));
                joined(s, instance, Out::out);
            },
            Why::Unfit, "n", "put a `split` before it",
        ),
        (&|s| joined(s, given(s), Out::colour), Why::TypeMismatch, "lined.colour -> joined.pieces", ""),
        (
            &|s| {
                let instance = on(s, Tone::EdgeOutline, In::colour, given(s).out(Out::colour));
                let twice = s.add(Split).named("twice");
                twice.whole(instance.out(Out::colour));
                joined(s, twice.instance(), Out::pieces);
            },
            Why::TypeMismatch, "n.colour -> twice.whole", "",
        ),
        (&|s| joined(s, s.add(Split).named("bare").instance(), Out::pieces), Why::MissingInput, "bare", "`whole`"),
        (
            &|s| {
                let (a, b) = (all(s, 2), s.unit(&[HOST]).named("b"));
                s.work_group(&[a, b]).named("nested");
            },
            Why::Placement, "nested", "`all`",
        ),
        (
            &|s| {
                let a = s.unit(&[HOST]).named("a");
                s.work_group(&[a, a]).named("twice");
            },
            Why::Twice, "twice", "`a`",
        ),
        (&|s| { all(s, 2).cores(3); }, Why::Placement, "all", ""),
        (&|s| s.default_unit(all(s, 2)), Why::Placement, "all", ""),
    ];
    for (state, why, at, named) in cases {
        let said = refused(state);
        assert!(said.iter().any(|e| *e == (why, at) && e.reason.contains(named)), "{why:?} at {at}, {named}: {said:?}");
        // Beside a node of no type to do with it, wrongly made: each says what it says alone.
        let beside = refused(&|s| {
            state(s);
            s.add(Tone::EdgeOutline).named("other").knob("zz", 1);
        });
        let (other, rest): (Vec<_>, Vec<_>) = beside.into_iter().partition(|e| e.at == "other");
        assert_eq!(rest, said);
        assert_eq!(other, [(Why::Unknown, "other"), (Why::MissingInput, "other"), (Why::MissingInput, "other")], "{why:?} at {at}");
        assert!(["`zz`", "`colour`", "`view`"].iter().zip(&other).all(|(n, e)| e.reason.contains(n)), "{other:?}");
    }
    let empty = Pipeline::default();
    empty.work_group(&[]);
    assert_eq!(empty.built().unwrap_err(), "a work group of no unit");
}

/// A work group a pipeline states of a unit that is not there: refused once, by the group, beside
/// whatever else is wrong; what is placed on it is said nothing of.
#[test]
fn a_member_that_is_not_there_is_refused_beside_another() {
    let lib = library();
    let mut g = split(&pipeline("spine"), "shade", "hits", "colour", 2);
    assert!(said(&g, &lib).is_empty());
    let group = g.topology.units.iter_mut().find(|u| u.is_group()).expect("a work group");
    group.members = vec!["gone".into()];
    assert_eq!(said(&g, &lib), [(Why::Unknown, "all")]);
    g.instances.push(instance_of("other", "edge_outline"));
    assert_eq!(said(&g, &lib), [(Why::Unknown, "all"), (Why::MissingInput, "other"), (Why::MissingInput, "other")]);
}

#[test]
fn a_pipeline_is_written_with_its_work_groups() {
    let g = split(&pipeline("spine"), "shade", "hits", "colour", 2);
    let compiled = mr_core::pipeline::by_name(&g).unwrap();
    for statement in ["let all = s.work_group(&[u0, u1]).named(\"all\");", ".within(all)", "s.instance(\"split\").named(\"cut\")"] {
        assert!(compiled.contains(statement), "{statement} in\n{compiled}");
    }
}

/// Whether `part` holds the view's number, of any type offering one.
fn is_the_number(part: &str) -> bool {
    mr_parts::view_numbers().iter().any(|f| f.part == part)
}

/// A pipeline split over a work group, as a pipeline's code compiled of it has it, comes with the
/// library its stages made, and says what each input node holds of itself, its stages not run again
/// (where a split made nodes they would refuse it): what the pipeline as written holds, the
/// view's number read behind the output among it; before, none.
#[test]
fn a_split_pipeline_as_compiled_holds_its_inputs_as_written() {
    let lib = mr_testing::numbered::library();
    let reads = |c: &str| lib.listed(c).is_some_and(|(_, make)| make().inputs.iter().any(|p| p.reads.iter().any(|(r, _)| is_the_number(r))));
    let refines = |c: &str| lib.node(c).is_some_and(|c| c.outputs.len() == 1 && !c.outputs[0].carries.is_empty());
    let reader = lib.nodes().iter().map(|(c, _)| *c).find(|c| reads(c) && refines(c)).expect("a reader of the number");
    let g = mr_testing::behind_the_output(&lib, &pipeline("spine"), reader);
    let g = split(&g, "shade", "hits", "colour", 2);
    let traced = mr_core::members::as_compiled(&g, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    let mut held = 0;
    for i in traced.pipeline.inputs.iter().filter(|i| g.inputs.iter().any(|w| w.name == i.name)) {
        let written = mr_parts::input_held(&g, &lib, &i.name).unwrap();
        let none = mr_core::InputElement::given(&i.ty, &mr_core::input::stored_type(&lib, &i.ty).unwrap(), 0);
        held += usize::from(written.0 != none);
        assert_eq!(traced.input_held(&i.name).unwrap().0, written.0, "{}", i.name);
    }
    assert!(held > 0, "no input holds a part");
}

/// The items [`Seeds`] gives, each below [`GRID`].
const ITEMS: u32 = 200;
/// The size of the grid the items scatter into: one row.
const GRID: [u32; 2] = [256, 1];

fn apis() -> (&'static str, &'static str) {
    mr_testing::planted::apis(&mr_parts::library())
}

/// A list of words; `items`: one that splits, as its stored form, into runs of items, or [`Dealt`].
fn words(name: &'static str, items: bool) -> mr_core::Port {
    let p = mr_testing::planted::list(name, apis());
    if items { p.splits_as_stored(mr_core::Across::Never).splits::<Dealt>() } else { p }
}

/// A list of words dealt out in turn, the first to the last member: a later member's items lie
/// between an earlier one's, and before all of them.
struct Dealt;

impl mr_core::Split for Dealt {
    const NAME: &'static str = "dealt";
    type Value = Vec<u32>;
    type Piece = Vec<u32>;
    const REACH: mr_core::Across = mr_core::Across::Never;
    fn count(v: &Vec<u32>) -> usize {
        v.len()
    }
    fn shares([w, h]: [u32; 2], members: usize) -> Vec<Cells> {
        let of = |k: usize| (0..w * h).skip(members - 1 - k).step_by(members);
        (0..members).map(|k| Cells::new(of(k).map(|i| i..i + 1))).collect()
    }
    fn piece(v: &Vec<u32>, cells: &Cells) -> Vec<u32> {
        cells.of(v, 1).flatten().copied().collect()
    }
    fn join(pieces: Vec<(Cells, Vec<u32>)>, _: Option<Vec<u32>>) -> Vec<u32> {
        mr_core::split::joined(pieces, 1)
    }
}

/// Once: `out` the items 0..ITEMS shuffled, `size` the grid's.
struct Seeds;

impl DynInstance for Seeds {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, (0..ITEMS).map(|v| (v * 37) % ITEMS).collect::<Vec<u32>>());
        io.write(Out::size, GRID.to_vec());
    }
}

fn seeds() -> Node {
    let writes = vec![Out::out.write(mr_core::Out::One), Out::size.write(mr_core::Out::One)];
    Node {
        outputs: vec![words("out", true), words("size", false)],
        functions: vec![FnDecl { writes, apis: vec![apis().0], ..FnDecl::new("seeds", Domain::Once) }],
        doc: "Planted seeds.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Seeds)))
    }
}

/// Over the items `in`: `out` each by [`numbered_as`].
fn numbered() -> Node {
    let (reads, writes) = (vec![In::r#in.read(Access::AtOwn)], vec![Out::out.write(mr_core::Out::One)]);
    Node {
        inputs: vec![words("in", true)],
        outputs: vec![words("out", true)],
        functions: vec![FnDecl { reads, writes, apis: vec![apis().0], ..FnDecl::new("number", In::r#in.items()) }],
        doc: "Planted: items numbered.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Numbered)))
    }
}

/// The low byte of item `v`, the number of items and the item's index `i`, in one word.
fn numbered_as(v: u32, count: u32, i: u32) -> u32 {
    v << 24 | count << 12 | i
}

struct Numbered;

impl DynInstance for Numbered {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (count, items) = io.items(io.read::<Vec<u32>>(In::r#in).iter());
        let out: Vec<u32> = items.map(|(i, &v)| numbered_as(v, count, i)).collect();
        io.write(Out::out, out);
    }
}

/// An item keeps its index in the whole set, and the set's count, on whichever member of a work
/// group it runs: given its piece by a split, and by an earlier node of the group.
#[test]
fn an_item_keeps_its_index_in_a_share() {
    let lib = library();
    let first: Vec<u32> = (0..ITEMS).map(|i| numbered_as((i * 37) % ITEMS, ITEMS, i)).collect();
    let second: Vec<u32> = (0..).zip(&first).map(|(i, &v)| numbered_as(v, ITEMS, i)).collect();
    for members in [0, 2, 3] {
        let g = built(|s| {
            let (seed, a, b) = (s.add(Planted::Seeds).named("s"), s.add(Planted::Numbered).named("a"), s.add(Planted::Numbered).named("b"));
            let (mut given, mut placed) = (seed.out(Out::out), [a, b]);
            if members > 0 {
                let group = all(s, members);
                placed = placed.map(|n| n.within(group));
                let cut = s.add(Split).named("cut");
                cut.whole(given);
                given = cut.pieces.into();
            }
            for (instance, name) in placed.into_iter().zip(["first", "second"]) {
                instance.read(In::r#in, given);
                given = instance.out(Out::out);
                let shown = if members > 0 {
                    let whole = s.add(Join).named(&format!("{name}_whole"));
                    whole.pieces(given.clone());
                    whole.whole.into()
                } else {
                    given.clone()
                };
                s.output(shown).named(name);
            }
        });
        for deterministic in [false, true] {
            let got: std::collections::HashMap<_, _> = mr_testing::stored_words(&mut made(&g, &lib, deterministic));
            for (name, want) in [("first", &first), ("second", &second)] {
                assert_eq!(&got[name], want, "{name} on {members} members, deterministic {deterministic}");
            }
        }
    }
}

/// Over the items `in`, scattering into the grid `size` gives, as `how` into `outputs`.
fn over_items(outputs: Vec<mr_core::Port>, how: Combine, new: fn(&mr_core::Knobs) -> Box<dyn DynInstance>) -> Node {
    let extent = In::size.extent(&mr_testing::planted::FLAT);
    let writes = (0..outputs.len()).map(|port| Write::Output { port, how: mr_core::Out::Scatter(how) }).collect();
    let outputs = outputs.into_iter().map(|o| o.sized(extent)).collect();
    let reads = vec![In::r#in.read(Access::AtOwn)];
    let f = FnDecl { reads, writes, pure: true, apis: vec![apis().0], ..FnDecl::new("scatter", In::r#in.items()) };
    Node {
        inputs: vec![words("in", true), words("size", false)],
        outputs,
        functions: vec![f],
        doc: "A planted scatter over items.",
        ..Node::new(mr_core::instance_maker(new))
    }
}

/// Each item summed into `count` and `weight` as their types state ([`mr_testing::planted::sum`]).
fn items_sum() -> Node {
    use mr_testing::planted::{Count, Weight, elements};
    let outputs = vec![elements::<Count>("count", apis(), "u32"), elements::<Weight>("weight", apis(), "f32")];
    over_items(outputs, Combine::Stated, |_| Box::new(SumItems))
}

/// Each item into `count` and `weight` at [`mr_testing::planted::sum_of`].
struct SumItems;

impl DynInstance for SumItems {
    fn call(&mut self, _: usize, io: &mut Io) {
        use mr_testing::planted::{Count, Weight};
        let n = (io.extent[0] * io.extent[1]) as usize;
        let (mut counts, mut weights) = (vec![Count(0); n], vec![Weight(0.0); n]);
        for &v in io.read::<Vec<u32>>(In::r#in) {
            let (i, c, w) = mr_testing::planted::sum_of(v);
            counts[i as usize].0 += c.0;
            weights[i as usize].0 += w.0;
        }
        io.write(Out::count, counts);
        io.write(Out::weight, weights);
    }
}

/// `items_sum` whose count's type states its sum ordered.
fn items_ordered() -> Node {
    let mut c = items_sum();
    let extent = c.outputs[0].extent;
    c.outputs[0] = mr_core::Port { extent, ..mr_testing::planted::elements::<mr_testing::planted::Ordered>("count", apis(), "u32") };
    c
}

/// `items_mark` stating nearest-wins and handing no keys.
fn items_unkeyed() -> Node {
    over_items(vec![words("mark", false)], Combine::Nearest, |_| Box::new(Mark))
}

/// Item `i` of the set, `v`: the index it lands on and its distance. On indices 0 to 2 the last
/// item is nearest, on 3 to 5 all are equally near, on 6 and 7 the distances are mixed.
fn near_of(i: u32, v: u32) -> (u32, f32) {
    let k = v % 8;
    let far = match k {
        0..=2 => ITEMS - i,
        3..=5 => 1,
        _ => (v * 37) % 61,
    };
    (k, far as f32)
}

/// Each item at [`near_of`] into `mark`, one more than its index in the whole set, nearest wins.
fn items_nearest() -> Node {
    over_items(vec![words("mark", false)], Combine::Nearest, |_| Box::new(Near))
}

struct Near;

impl DynInstance for Near {
    fn call(&mut self, _: usize, io: &mut Io) {
        let mut mark = mr_core::Nearest::new(io.extent, 0u32);
        for (i, &v) in io.items(io.read::<Vec<u32>>(In::r#in).iter()).1 {
            let (k, t) = near_of(i, v);
            mark.of_item(i);
            mark.put(k, t, i + 1);
        }
        io.write_keys(Out::mark, &mark);
        io.write(Out::mark, mark.into_values());
    }
}

/// Each item v at index v of `mark`, as 7 v + 1, uniquely.
struct Mark;

impl DynInstance for Mark {
    fn call(&mut self, _: usize, io: &mut Io) {
        let mut mark = vec![0u32; (io.extent[0] * io.extent[1]) as usize];
        for &v in io.read::<Vec<u32>>(In::r#in) {
            mark[v as usize] = 7 * v + 1;
        }
        io.write(Out::mark, mark);
    }
}

fn items_mark() -> Node {
    over_items(vec![words("mark", false)], Combine::Unique, |_| Box::new(Mark))
}

/// The seeds' items scattered by `node`, its outputs `shown`: on one unit (`members` 0)
/// or on a work group of `members`, the items split going in and the size, where `cut_size`, too.
fn scattering(node: Planted, shown: &[Out], members: usize, cut_size: bool) -> BuiltPipeline {
    built(|s| {
        let seed = s.add(Planted::Seeds).named("s");
        let mut p = s.add(node).named("p");
        if members > 0 {
            p = p.within(all(s, members));
            let cut = s.add(Split).named("cut");
            cut.whole(seed.out(Out::out));
            p.read(In::r#in, cut.pieces);
        } else {
            p.read(In::r#in, seed.out(Out::out));
        }
        if cut_size {
            let cut = s.add(Split).named("cut_size");
            cut.whole(seed.out(Out::size));
            p.read(In::size, cut.pieces);
        } else {
            p.read(In::size, seed.out(Out::size));
        }
        for &port in shown {
            s.output(p.out(port)).named(port.name());
        }
    })
}

#[test]
fn a_scatter_on_a_work_group_joins_the_members_grids_by_its_combine() {
    let lib = library();
    let outputs = |g: &BuiltPipeline, deterministic: bool| -> Vec<(String, Vec<u32>)> {
        let mut p = made(g, &lib, deterministic);
        let mut got: Vec<_> = (0..2).flat_map(|_| p.next_stored().unwrap_or_else(|f| panic!("{f}"))).map(|(n, w, _)| (n, w.to_vec())).collect();
        got.sort();
        got
    };
    for (node, shown) in [(Planted::ItemsSum, &[Out::count, Out::weight][..]), (Planted::ItemsMark, &[Out::mark][..])] {
        let one = outputs(&scattering(node, shown, 0, false), false);
        assert!(one.iter().all(|(_, w)| w.iter().any(|&x| x != w[0])), "{node:?}: nothing to see");
        for members in [2, 3] {
            for deterministic in [false, true] {
                let got = outputs(&scattering(node, shown, members, false), deterministic);
                assert_eq!(got, one, "{node:?} on {members} members, deterministic {deterministic}");
            }
        }
    }
    // An ordered combine, and an extent read in pieces, refused by name.
    let ordered = said(&scattering(Planted::ItemsOrdered, &[Out::count], 2, false), &lib);
    let named = ["`scatter`", "`count`", "`u32 sum`"];
    assert!(ordered.iter().any(|e| e.why == Why::Unfit && named.iter().all(|n| e.reason.contains(n))), "{ordered:?}");
    let cut = said(&scattering(Planted::ItemsSum, &[Out::count], 2, true), &lib);
    assert!(cut.iter().any(|e| e.why == Why::Unfit && ["`size`", "`count`"].iter().all(|n| e.reason.contains(n))), "{cut:?}");
}

/// The items landing on one index at different distances, the nearest in the first share, in the
/// last or equally near in several: on a work group the grid is that of one unit, the lowest item
/// of equally near ones winning, whether the members' items lie one after the other or are dealt
/// out in turn. A node handing no keys fails the run, named.
#[test]
fn a_nearest_wins_scatter_on_a_work_group_joins_by_the_keys_its_members_hand() {
    let lib = library();
    let mut want = vec![0u32; GRID[0] as usize];
    let mut best = [f32::INFINITY; 8];
    for i in 0..ITEMS {
        let (k, t) = near_of(i, (i * 37) % ITEMS);
        if t < best[k as usize] {
            (best[k as usize], want[k as usize]) = (t, i + 1);
        }
    }
    assert!(want[..3].iter().all(|&w| w > ITEMS * 2 / 3) && want[3..6].iter().all(|&w| (1..=8).contains(&w)), "{want:?}");
    for (members, by) in [(0, None), (2, None), (3, None), (2, Some("dealt")), (3, Some("dealt"))] {
        let mut g = scattering(Planted::ItemsNearest, &[Out::mark], members, false);
        if members > 0 {
            mr_testing::instance_mut(&mut g, "cut").by = by.map(Into::into);
        }
        for deterministic in [false, true] {
            let mut p = made(&g, &lib, deterministic);
            for _ in 0..2 {
                let got: std::collections::HashMap<_, _> = mr_testing::stored_words(&mut p);
                assert_eq!(got["mark"], want, "{members} members, by {by:?}, deterministic {deterministic}");
            }
        }
    }
    for deterministic in [false, true] {
        let mut p = made(&scattering(Planted::ItemsUnkeyed, &[Out::mark], 2, false), &lib, deterministic);
        let failure = p.next_values().expect_err("no keys handed").to_string();
        assert!(failure.contains("p did not hand the keys of its nearest-wins scatter `mark`"), "{failure}");
    }
}

/// Faces drawn on a work group: the hits of one unit, word for word, of the face met;
/// neighbours share edges, where both are equally near.
#[test]
fn faces_drawn_on_a_work_group_give_the_hits_of_one_unit() {
    let lib = mr_parts::library();
    // Three sheets one behind another, the nearest and lowest last.
    let mut faces = vec![];
    for (z, top) in [(9i32, 3), (8, 1), (7, -1)] {
        for (x, y) in (-4..4).flat_map(|x| (-3..top).map(move |y| (x, y))) {
            faces.push([x, y, z, 0, 0, -1, 10 - z]);
        }
    }
    let count = faces.len();
    let hits = |members: usize, deterministic: bool| {
        let g = built(|s| {
            let view = s.input("camera data").named("view");
            for (field, v) in [("w", SIZE[0]), ("h", SIZE[1])] {
                view.field(field, f64::from(v));
            }
            for (field, v) in [("x", 0.0), ("y", 0.0), ("z", 0.0), ("tx", 0.0), ("ty", 0.0), ("tz", 1.0)] {
                view.field(field, v);
            }
            let given = s.input("faces").named("faces");
            let cam = s.add(ViewCamera::PinholeCamera).named("cam");
            cam.view(view);
            let mut drawn = s.add(FaceHits::FaceRaster).named("drawn");
            if members > 0 {
                drawn = drawn.within(all(s, members));
                let cut = s.add(Split).named("cut");
                cut.whole(given);
                drawn.faces(cut.pieces);
            } else {
                drawn.faces(given);
            }
            drawn.camera(cam.camera);
            drawn.view(view);
            s.output(drawn.hits).named("hits");
        });
        let mut p = made(&g, &lib, deterministic);
        let element = p.input_element("faces").unwrap().clone();
        p.set_input("faces", &element, faces.as_flattened().iter().map(|&w| w as u32).collect()).unwrap();
        let (_, words, form) = p.next_stored().unwrap_or_else(|f| panic!("{f}")).remove(0);
        let cell = ["cx", "cy", "cz"].map(|c| form.fields.iter().find(|f| f.name == c).expect("the cell met").word);
        // Of a hit the place of its face in the list; of a miss none.
        let met = |h: &[u32]| faces.iter().position(|f| f[..3] == cell.map(|w| h[w] as i32));
        let met: std::collections::BTreeSet<usize> = words.chunks(form.words).filter_map(met).collect();
        (words.to_vec(), met)
    };
    let (want, met) = hits(0, false);
    // Faces of the first share seen and of the last.
    assert!(met.iter().any(|&i| i < count / 3) && met.iter().any(|&i| i >= count * 2 / 3), "{met:?}");
    for members in [2, 3] {
        for deterministic in [false, true] {
            assert!(hits(members, deterministic).0 == want, "{members} members, deterministic {deterministic}: other hits");
        }
    }
}

/// A piece of triangles holding parts holds its triangles' parts.
#[test]
fn a_piece_of_triangles_keeps_the_parts_they_hold() {
    let lib = mr_parts::library();
    let plain = lib.node("triangle_query").unwrap().inputs[0].clone();
    let port = plain.holding(mr_core::PartBits::MAX);
    let (form, plain) = (port.stored.unwrap(), plain.stored.unwrap());
    assert!(form.words > plain.words);
    let words: Vec<u32> = (0..12 * form.words as u32).map(|i| (i as f32).to_bits()).collect();
    let whole = (form.download)(&words, None, form.held);
    // As the triangles hold them: a material is a smaller number.
    let words = (form.upload)(&whole);
    let split = &port.splittings[0];
    for cells in split.shares([split.count(&whole) as u32, 1], 3).unwrap() {
        let want: Vec<u32> = cells.of(&words, form.words).flatten().copied().collect();
        assert_eq!((form.upload)(&split.piece(&whole, &cells)), want, "{cells:?}");
    }
}
