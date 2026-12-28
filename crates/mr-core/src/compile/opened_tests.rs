//! Which devices are opened: those something read runs on, once it is known what is read.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::*;
use crate::pipeline::Pipeline;

crate::parts! {
    Planted {
        Source = "source", FarSource = "far source", Double = "double", Taking = "taking",
        FarTaking = "far taking", FarDouble = "far double",
    }
}

/// Why the planted device cannot be opened.
const NO_DEVICE: &str = "planted: no such device";

/// The planted device: whether it can be opened, and how often it was.
#[derive(Clone, Default)]
struct Far(Arc<(AtomicBool, AtomicUsize)>);

impl Far {
    fn opened(&self) -> usize {
        self.0.1.load(Ordering::SeqCst)
    }
    /// The library of the tests with an API reaching the device, and in it `far source` (one) and
    /// `far taking` (twice what an asynchronous edge gives); `taking` is that in the host's API.
    fn library(&self) -> Library {
        let mut lib = knobbed();
        let far = self.clone();
        let open = move |_: &str| -> Result<Box<dyn Backend>, String> {
            if !far.0.0.load(Ordering::SeqCst) {
                return Err(NO_DEVICE.into());
            }
            far.0.1.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(NativeBackend))
        };
        let reaches = || vec![crate::Reach { device: "far", host: false }];
        let api = crate::ApiDecl { reaches, open: crate::opener(open), ..lib.apis()[0].1.clone() };
        lib.apis_mut().push(("far api", api));
        let there = |mut c: Node| {
            c.functions[0].apis = vec!["far api"];
            c
        };
        let taking = || Node { inputs: vec![Port::of::<u32>("in")], ..node(true, num("out")) };
        lib.nodes_mut().push(("far source", crate::node_maker(move || there(node(false, num("out"))))));
        lib.nodes_mut().push(("far taking", crate::node_maker(move || there(taking()))));
        lib
    }
}

/// What a planted pipeline shows of its node instances beside `here`, a node instance of the host.
type Beside = for<'s> fn(&'s Pipeline) -> crate::pipeline::NodeInstance<'s>;

/// `here` shown, and the node instance `beside` gives, shown too where `read`.
fn beside(beside: Beside, read: bool) -> BuiltPipeline {
    built(|s| {
        s.output(s.add(Planted::Source).named("here").out("out")).named("here");
        let instance = beside(s);
        if read {
            s.output(instance.out("out")).named("there");
        }
    })
}

/// The refusal of `there`, read, in `far`'s library: of the device, naming the node instance.
fn refusal(way: Beside, far: &Far) -> String {
    let refused = CompiledPipeline::refused(&beside(way, true), &far.library(), narrowed_at_once());
    assert_eq!(refused, [(Why::unopened(), "far")]);
    let said = refused[0].to_string();
    assert!(["`there`", NO_DEVICE].iter().all(|w| said.contains(w)), "{said}");
    said
}

/// The ways `there` stands on the device unread: alone; read by a node instance nobody reads; so
/// over asynchronous edges, `there` being a part of its own (its reader beside it, or a part too).
const WAYS: [Beside; 4] = [
    |s| s.add(Planted::FarSource).named("there").within(s.unit(&["far"]).named("u")),
    |s| {
        let there = s.add(Planted::FarSource).named("there").within(s.unit(&["far"]).named("u"));
        let after = s.add(Planted::Double).named("after");
        after.read("in", there.out("out"));
        after
    },
    |s| {
        let there = s.add(Planted::FarSource).named("there").within(s.unit(&["far"]).named("u"));
        let after = s.add(Planted::Taking).named("after");
        after.read("in", there.out("out")).asynchronous();
        after
    },
    |s| {
        let there = s.add(Planted::FarTaking).named("there").within(s.unit(&["far"]).named("u"));
        there.read("in", s.add(Planted::Source).named("first").out("out")).asynchronous();
        let after = s.add(Planted::Taking).named("after");
        after.read("in", there.out("out")).asynchronous();
        let last = s.add(Planted::Taking).named("last");
        last.read("in", after.out("out")).asynchronous();
        last
    },
];

/// The value of output `name` once every producer gave some.
fn given(p: &mut CompiledPipeline, name: &str) -> u32 {
    (0..8).for_each(|_| _ = p.next_values().unwrap());
    p.next_values().unwrap().iter().find(|o| o.name == name).unwrap_or_else(|| panic!("no output {name}")).words[0]
}

/// A node instance nobody reads, whatever stands between, refuses nothing by its device, which is
/// not even opened; the same node instance read is refused, naming node instance and device, and
/// with the device there it gives its value.
#[test]
fn a_device_is_opened_only_for_what_is_read() {
    for (k, way) in WAYS.into_iter().enumerate() {
        let far = Far::default();
        let lib = far.library();
        let compile = |read: bool| CompiledPipeline::compile_with(&beside(way, read), &lib, narrowed_at_once());
        let mut p = compile(false).unwrap_or_else(|e| panic!("way {k}: {e:?}"));
        assert_eq!(given(&mut p, "here"), 1, "way {k}");
        let refused: Vec<String> = compile(true).err().expect("refused").iter().map(|e| e.to_string()).collect();
        assert_eq!(refused, [refusal(way, &far)], "way {k}");
        assert!(CompiledPipeline::refused(&beside(way, false), &lib, narrowed_at_once()).is_empty(), "way {k}");
        far.0.0.store(true, Ordering::SeqCst);
        let mut p = compile(false).unwrap();
        assert_eq!((given(&mut p, "here"), far.opened()), (1, 0), "way {k}: opened for nobody");
        let mut p = compile(true).unwrap();
        let value = [1, 2, 2, 8][k];
        assert_eq!((given(&mut p, "there"), far.opened()), (value, 1), "way {k}");
    }
}

/// An output first asked for while the pipeline runs has its device opened then, and is given;
/// where it cannot be, it is refused then in the same words and the pipeline runs on.
#[test]
fn a_device_is_opened_when_an_output_on_it_is_asked_for() {
    for (k, way) in WAYS.into_iter().enumerate() {
        for there in [false, true] {
            let far = Far::default();
            let mut p = CompiledPipeline::compile_with(&beside(way, false), &far.library(), narrowed_at_once()).unwrap();
            p.want_outputs(Some(&["here"])).unwrap();
            p.take_pipeline(&beside(way, true));
            p.finish_builds();
            assert_eq!(p.took_pipeline(), Some(Ok(())), "way {k}");
            assert_eq!((given(&mut p, "here"), far.opened()), (1, 0), "way {k}");
            far.0.0.store(there, Ordering::SeqCst);
            p.want_outputs(None).unwrap();
            assert_eq!(given(&mut p, "here"), 1, "way {k}");
            if there {
                assert_eq!((given(&mut p, "there"), far.opened()), ([1, 2, 2, 8][k], 1), "way {k}: {:?}", p.asking().refused);
            } else {
                assert_eq!(p.asking().refused, [(None, refusal(way, &far))], "way {k}");
            }
        }
    }
}

/// A part giving one thing read and another nobody reads, which alone needs a device that cannot be
/// opened, gives the first.
#[test]
fn a_part_makes_what_is_read_where_the_rest_cannot_be_made() {
    let far = Far::default();
    let g = |read: bool| {
        built(|s| {
            let k = s.unit(&["far"]).named("k");
            let shared = s.add(Planted::Source).named("shared");
            let (near, there) = (s.add(Planted::Double).named("near"), s.add(Planted::FarDouble).named("there").within(k));
            near.read("in", shared.out("out"));
            there.read("in", shared.out("out"));
            let (a, b) = (s.add(Planted::Taking).named("a"), s.add(Planted::Taking).named("b"));
            a.read("in", near.out("out")).asynchronous();
            b.read("in", there.out("out")).asynchronous();
            s.output(a.out("out")).named("a");
            if read {
                s.output(b.out("out")).named("b");
            }
        })
    };
    let mut lib = far.library();
    lib.nodes_mut().push(("far double", crate::node_maker(|| {
        let mut c = node(true, num("out"));
        c.functions[0].apis = vec!["far api"];
        c
    })));
    let mut p = CompiledPipeline::compile_with(&g(false), &lib, narrowed_at_once()).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(given(&mut p, "a"), 4);
    p.want_outputs(Some(&["a"])).unwrap();
    p.take_pipeline(&g(true));
    p.finish_builds();
    assert_eq!(p.took_pipeline(), Some(Ok(())));
    assert_eq!((given(&mut p, "a"), far.opened()), (4, 0));
    far.0.0.store(true, Ordering::SeqCst);
    p.want_outputs(None).unwrap();
    assert_eq!((given(&mut p, "a"), given(&mut p, "b"), far.opened()), (4, 4, 1), "{:?}", p.asking().refused);
}
