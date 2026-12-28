//! Optional functions of an edge type, chosen at compile time, and their defaults. With planted
//! parts: a type of open functions (a table of values, `get(k)`) stating the optional `zero(lo, hi)`
//! (are all values in `lo..hi` zero?) with a default, and `top()` with none; a provider offering
//! `zero` and one not; a reader with code with `zero` and code without (which code is built follows
//! the provider: its calls of `get` on the CPU, its shader on the GPU, where the other code leaves
//! no trace), a reader requiring `zero` (the provider's own or the default, also in a run with no
//! value yet), a reader requiring `top` of a provider lacking it refused, and one requiring `rest`
//! where the API its code runs in has no default. With the library: the plain pipeline's walk over
//! a storage offering `empty` and one not (each storage's own `empty` is the node checks'), on
//! the CPU and the GPU, fused and not, equal to the plain pipeline as stated, the choice reported
//! per edge and seen in the shader.
use mr_testing::{pipeline_fed, recorded, stored_words, unopened};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use mr_core::EdgeFn;
use mr_core::{
    Access, Node, Domain, DynInstance, Extent, FnDecl, FnGiven, Given, BuiltPipeline,
    InputRole, Io, Library, Options, Port, Read, TypeFn, Write, Why,
};
use mr_parts::passed;
use mr_parts::image::Image;
use mr_testing::planted;
use mr_core::pipeline::{Part as _, Pipeline};
use mr_testing::placed;
use mr_testing::built;

mr_core::roles! { in { table, of, ks, size } out { table, out, ks, size } }

mr_core::parts! {
    Planted {
        Size = "size", Seeker = "seeker", Zeros = "zeros", Topper = "topper",
        PlainTable = "plain_table", Rests = "rests", Reads = "reads", LateRests = "late_rests",
        Full = "full", LateReads = "late_reads",
        FastTable = "fast_table", LateFast = "late_fast", LateZeros = "late_zeros",
        ZeroFast = "zero_fast", ZeroZeros = "zero_zeros",
    }
}

/// The planted table's values; `get(k)` is 0 past them.
const DATA: [u32; 16] = [0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 9];
const N: u32 = DATA.len() as u32;

/// What the planted providers count and the recording back end records: one per library, so
/// tests run side by side.
#[derive(Default)]
struct Seen {
    /// Calls of `get` on the CPU.
    gets: AtomicU64,
    /// The sources of the shaders the text API built since the last call of [`Seen::recorded`].
    sources: recorded::Sources,
}

impl Seen {
    fn recorded(&self) -> Vec<String> {
        std::mem::take(&mut *self.sources.lock().unwrap())
    }
}

trait Table {
    fn get(&self, k: u32) -> u32;
    /// Optional: `true` only if every value in `lo..hi` is 0; the default cannot say.
    fn zero(&self, lo: u32, hi: u32) -> bool {
        let _ = (lo, hi);
        false
    }
    /// Optional: `true` only if every value from `k` on is 0; the default cannot say.
    fn rest(&self, k: u32) -> bool {
        let _ = k;
        false
    }
}

type TableValue = Arc<dyn Table + Send + Sync>;

fn apis() -> (&'static str, &'static str) {
    mr_testing::planted::apis(&mr_parts::library())
}

const ZERO_DEFAULT: &str = "
fn $self.PORT.zero(lo: u32, hi: u32) -> bool {
    // the default of zero
    return false;
}
";

/// The planted type's optional functions, stated by the type: `rest` has a default in another text
/// API than the one here, `top` none.
fn type_fns() -> [TypeFn; 3] {
    static FNS: OnceLock<[TypeFn; 3]> = OnceLock::new();
    *FNS.get_or_init(|| {
        let zero: &'static [(&'static str, &'static str)] = Vec::leak(vec![(apis().1, ZERO_DEFAULT)]);
        [
            TypeFn {
                name: "zero",
                default: zero,
                functions: const { &[EdgeFn::closure("zero", &[("lo", passed::COUNT), ("hi", passed::COUNT)], passed::YES)] },
            },
            TypeFn { name: "top", ..Default::default() },
            TypeFn { name: "rest", default: &[("another", "")], ..Default::default() },
        ]
    })
}

/// A port carrying a table.
fn table(name: &'static str) -> Port {
    let port = Port::of::<TableValue>(name).functions(const { &[EdgeFn::closure("get", &[("k", passed::COUNT)], passed::COUNT)] });
    type_fns().into_iter().fold(port, Port::type_fn)
}

/// A list of words: one `u32` per element.
fn list(name: &'static str) -> Port {
    planted::list(name, apis())
}

fn node(inputs: Vec<Port>, outputs: Vec<Port>, f: FnDecl, new: impl Fn(&mr_core::Knobs) -> Box<dyn DynInstance> + Send + Sync + 'static, wgsl: &'static str) -> Node {
    planted::node(inputs, outputs, vec![f], new, "", wgsl, apis())
}

/// A provider's values: [`DATA`], `get` counted; `fast`: answers `zero` itself.
struct Data {
    fast: bool,
    seen: Arc<Seen>,
}

impl Table for Data {
    fn get(&self, k: u32) -> u32 {
        self.seen.gets.fetch_add(1, Ordering::Relaxed);
        DATA.get(k as usize).copied().unwrap_or(0)
    }
    fn zero(&self, lo: u32, hi: u32) -> bool {
        self.fast && !DATA.iter().enumerate().any(|(k, &v)| v != 0 && lo as usize <= k && k < hi as usize)
    }
}

struct Provider(bool, Arc<Seen>);

impl DynInstance for Provider {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write::<TableValue>(Out::table, Arc::new(Data { fast: self.0, seen: self.1.clone() }));
    }
}

const GET_WGSL: &str = "
fn $self.table.get(k: u32) -> u32 {
    if (k == 6u) { return 3u; }
    if (k == 15u) { return 9u; }
    return 0u;
}
";

const FAST_WGSL: &str = "
fn $self.table.get(k: u32) -> u32 {
    if (k == 6u) { return 3u; }
    if (k == 15u) { return 9u; }
    return 0u;
}
fn $self.table.zero(lo: u32, hi: u32) -> bool {
    // the provider's own zero
    return !((lo <= 6u && 6u < hi) || (lo <= 15u && 15u < hi));
}
";

fn provider_decl() -> FnDecl {
    FnDecl {
        writes: vec![Write::Output { port: 0, how: mr_core::Out::Callable }],
        apis: vec![apis().0, apis().1],
        ..FnDecl::new("table", Domain::Open)
    }
}

/// A provider not offering `zero`.
fn plain_table(seen: Arc<Seen>) -> Node {
    node(vec![], vec![table("table")], provider_decl(), move |_| Box::new(Provider(false, seen.clone())), GET_WGSL)
}

/// A provider offering `zero`.
fn fast_table(seen: Arc<Seen>) -> Node {
    node(vec![], vec![table("table").offers("zero")], provider_decl(), move |_| Box::new(Provider(true, seen.clone())), FAST_WGSL)
}

/// Per index `k` of a grid `size` states: the first non-zero value at or after `k` (0 if
/// none); with `zero`, blocks of four found all zero are passed over.
fn seek<const FAST: bool>(t: &(dyn Table + Send + Sync), k: u32) -> u32 {
    let mut j = k;
    while j < N {
        if FAST && j.is_multiple_of(4) && t.zero(j, j + 4) {
            j += 4;
            continue;
        }
        let v = t.get(j);
        if v != 0 {
            return v;
        }
        j += 1;
    }
    0
}

struct Seeker<const FAST: bool>;

impl<const FAST: bool> DynInstance for Seeker<FAST> {
    fn call(&mut self, _: usize, io: &mut Io) {
        let t: TableValue = io.read::<TableValue>(In::table).clone();
        io.write(Out::out, io.places().map(|px| seek::<FAST>(&*t, px[0])).collect::<Vec<u32>>());
    }
}

const SEEK_WGSL: &str = "
fn $self.seek(px: vec2<u32>, extent: vec2<u32>) -> u32 {
    var j = px.x;
    while (j < 16u) {
$if table.zero
        // the code with zero
        if (j % 4u == 0u && $table.zero(j, j + 4u)) {
            j += 4u;
            continue;
        }
$else
        // the code without zero
$end
        let v = $table.get(j);
        if (v != 0u) { return v; }
        j += 1u;
    }
    return 0u;
}
";

fn grid_decl(name: &'static str) -> FnDecl {
    FnDecl {
        reads: vec![Read::Input { input: 1, how: Access::Calls }],
        writes: vec![Write::Output { port: 0, how: mr_core::Out::One }],
        apis: vec![apis().0, apis().1],
        ..FnDecl::new(name, Domain::Grid(Extent { input: 0, shape: &planted::FLAT }))
    }
}

/// A reader with code with `zero` and code without.
fn seeker() -> Node {
    node(
        vec![list("size"), table("table").chooses("zero")],
        vec![list("out")],
        grid_decl("seek"),
        |k| if k.offers(In::table, "zero") { Box::new(Seeker::<true>) } else { Box::new(Seeker::<false>) },
        SEEK_WGSL,
    )
}

/// Per index `k`: 1 if `zero(k, k + 4)`, else 0.
struct Zeros;

impl DynInstance for Zeros {
    fn call(&mut self, _: usize, io: &mut Io) {
        let t: TableValue = io.read::<TableValue>(In::table).clone();
        io.write(Out::out, io.places().map(|px| t.zero(px[0], px[0] + 4) as u32).collect::<Vec<u32>>());
    }
}

const ZEROS_WGSL: &str = "
fn $self.zeros(px: vec2<u32>, extent: vec2<u32>) -> u32 {
    return select(0u, 1u, $table.zero(px.x, px.x + 4u));
}
";

/// A reader requiring `zero`.
fn zeros() -> Node {
    node(
        vec![list("size"), table("table").requires("zero")],
        vec![list("out")],
        grid_decl("zeros"),
        |_| Box::new(Zeros),
        ZEROS_WGSL,
    )
}

/// A reader requiring `top`, which has no default.
fn topper() -> Node {
    node(
        vec![list("size"), table("table").requires("top")],
        vec![list("out")],
        grid_decl("top"),
        |_| Box::new(Seeker::<false>),
        "fn $self.top(px: vec2<u32>, extent: vec2<u32>) -> u32 { return $table.top(); }\n",
    )
}

/// Per index `k`: the table's value at `k + 1`.
struct Reads;

impl DynInstance for Reads {
    fn call(&mut self, _: usize, io: &mut Io) {
        let t: TableValue = io.read::<TableValue>(In::table).clone();
        io.write(Out::out, io.places().map(|px| t.get(px[0] + 1)).collect::<Vec<u32>>());
    }
}

/// A reader using no optional function.
fn reads() -> Node {
    node(
        vec![list("size"), table("table")],
        vec![list("out")],
        grid_decl("reads"),
        |_| Box::new(Reads),
        "fn $self.reads(px: vec2<u32>, extent: vec2<u32>) -> u32 { return $table.get(px.x + 1u); }\n",
    )
}

/// The table whose value at `k` is 1 if `rest(k)` of the table inside, else 0.
struct Rests(TableValue);

impl Table for Rests {
    fn get(&self, k: u32) -> u32 {
        self.0.rest(k) as u32
    }
}

struct RestsInstance;

impl DynInstance for RestsInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let t: TableValue = io.read::<TableValue>(In::of).clone();
        io.write::<TableValue>(Out::table, Arc::new(Rests(t)));
    }
}

/// Open functions requiring `name` of the table they read.
fn rests(name: &'static str) -> Node {
    let f = FnDecl { reads: vec![In::of.read(Access::Calls)], ..provider_decl() };
    let wgsl = "fn $self.table.get(k: u32) -> u32 { return select(0u, 1u, $of.rest(k)); }\n";
    node(vec![table("of").requires(name)], vec![table("table")], f, |_| Box::new(RestsInstance), wgsl)
}

/// The library with the planted parts, its text API recording shaders.
fn library(seen: &Arc<Seen>) -> Library {
    let lib = mr_parts::library();
    let mut lib = recorded::recording(lib, &seen.sources, |a| !a.facts.native);
    let table = |make: fn(Arc<Seen>) -> Node| {
        let seen = seen.clone();
        mr_core::node_maker(move || make(seen.clone()))
    };
    lib.nodes_mut().extend([
        (Planted::Size.name(), mr_core::node_maker(|| planted::size(&[N, 1], apis()))),
        ("plain_table", table(plain_table)),
        ("fast_table", table(fast_table)),
        (Planted::Seeker.name(), mr_core::node_maker(seeker)),
        (Planted::Zeros.name(), mr_core::node_maker(zeros)),
        (Planted::Topper.name(), mr_core::node_maker(topper)),
        (Planted::Reads.name(), mr_core::node_maker(reads)),
        (Planted::Rests.name(), mr_core::node_maker(|| rests("rest"))),
    ]);
    lib
}

/// A pipeline of the planted parts over provider `table`, the readers in unit `gpu` with it if
/// `gpu`, the reader requiring `zero` among them if `zeros`.
fn planted_pipeline(table: Planted, gpu: bool, zeros: bool) -> BuiltPipeline {
    built(|s| {
        let gpu = gpu.then(|| s.unit(&["gpu"]));
        let n = s.add(Planted::Size).named("n");
        let t = placed(s.add(table).named("t"), gpu);
        let seek = placed(s.add(Planted::Seeker).named("s"), gpu);
        let zeros = zeros.then(|| placed(s.add(Planted::Zeros).named("z"), gpu));
        for reader in [Some(seek), zeros].into_iter().flatten() {
            reader.read(In::size, n.out(Out::size));
            reader.read(In::table, t.out(Out::table));
        }
        s.output(seek.out(Out::out)).named("seek");
        if let Some(z) = zeros {
            s.output(z.out(Out::out)).named("zeros");
        }
    })
}

/// Whether a GPU opens here.
fn gpu_opens(lib: &Library) -> bool {
    match mr_core::CompiledPipeline::compile(&planted_pipeline(Planted::PlainTable, true, true), lib) {
        Ok(_) => true,
        Err(e) => {
            assert!(unopened(&e), "{e:?}");
            eprintln!("SKIPPED on the GPU: {e:?}");
            false
        }
    }
}

/// How the optional functions came to the reader of `edge`.
fn given(p: &mr_core::CompiledPipeline, edge: &str) -> Vec<FnGiven> {
    p.edges().iter().find(|e| e.edge == edge).unwrap_or_else(|| panic!("no edge {edge}")).functions.clone()
}

/// The reader choosing gets the code with `zero` from the provider offering it and the code
/// without from the other, chosen at compile time: on the CPU its node object (seen by its
/// calls of `get`), on the GPU its shader holding the chosen code only; the reader requiring
/// `zero` gets the provider's own or the type's default, which cannot say; the reader choosing
/// gives the same either way.
#[test]
fn the_reader_s_code_follows_what_its_input_offers() {
    let seen = Arc::new(Seen::default());
    let lib = library(&seen);
    let seek: Vec<u32> = (0..N).map(|k| seek::<false>(&Data { fast: false, seen: seen.clone() }, k)).collect();
    let gpu = gpu_opens(&lib);
    let mut gets = HashMap::new();
    for on_gpu in [false, true] {
        if on_gpu && !gpu {
            continue;
        }
        for (table, fast) in [(Planted::PlainTable, false), (Planted::FastTable, true)] {
            let what = format!("{table:?}, {}", if on_gpu { "gpu" } else { "cpu" });
            seen.recorded();
            let g = planted_pipeline(table, on_gpu, true);
            let mut p = mr_core::CompiledPipeline::compile(&g, &lib).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            let sources = seen.recorded();
            let zeros: Vec<u32> = (0..N).map(|k| Data { fast, seen: seen.clone() }.zero(k, k + 4) as u32).collect();
            assert_eq!(zeros.contains(&1), fast, "{what}: only its own says so of some");
            let (choose, require) = if fast { (Given::Own, Given::Own) } else { (Given::Without, Given::Default) };
            assert_eq!(given(&p, "t.table -> s.table"), vec![FnGiven { name: "zero", how: choose }], "{what}");
            assert_eq!(given(&p, "t.table -> z.table"), vec![FnGiven { name: "zero", how: require }], "{what}");
            let shown = p.edges().iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n");
            assert!(shown.contains(if fast { "`zero` offered" } else { "`zero` not offered" }), "{what}: {shown}");
            assert_eq!(shown.contains("its type's default"), !fast, "{what}: the default in use is named: {shown}");
            for run in 0..2 {
                let out = stored_words(&mut p);
                assert_eq!(out["seek"], seek, "{what}, run {run}");
                assert_eq!(out["zeros"], zeros, "{what}, run {run}");
            }
            if on_gpu {
                let seeking: Vec<&String> = sources.iter().filter(|s| s.contains("the code with zero")).collect();
                let plain: Vec<&String> = sources.iter().filter(|s| s.contains("the code without zero")).collect();
                assert_eq!((seeking.len(), plain.len()), if fast { (1, 0) } else { (0, 1) }, "{what}: the chosen code alone");
                for s in &sources {
                    let (with, default, own) = (s.contains("the code with zero"), s.contains("the default of zero"), s.contains("the provider's own zero"));
                    assert!(!(with && !fast), "{what}: the code with `zero` built for a provider lacking it");
                    assert!(!(default && fast), "{what}: the default built where the provider offers `zero`");
                    if s.contains("__zeros(") || s.contains("zeros(px") {
                        assert!(if fast { own } else { default }, "{what}: {s}");
                    }
                }
            } else {
                // The reader choosing, alone.
                let mut p = mr_core::CompiledPipeline::compile(&planted_pipeline(table, false, false), &lib).unwrap_or_else(|e| panic!("{what}: {e:?}"));
                seen.gets.store(0, Ordering::Relaxed);
                assert_eq!(stored_words(&mut p)["seek"], seek, "{what}, alone");
                gets.insert(fast, seen.gets.load(Ordering::Relaxed));
            }
        }
    }
    assert!(gets[&true] < gets[&false], "the code with `zero` asks `get` less: {gets:?}");
}

/// A reader requiring a function its provider lacks and its type has no default for is
/// refused when the pipeline compiles, naming both nodes and the function.
#[test]
fn a_required_function_without_default_is_refused() {
    let seen = Arc::new(Seen::default());
    let lib = library(&seen);
    for table in [Planted::PlainTable, Planted::FastTable] {
        let text = |s: &Pipeline| {
            let n = s.add(Planted::Size).named("n");
            let t = s.add(table).named("t");
            let x = s.add(Planted::Topper).named("x");
            x.read(In::size, n.out(Out::size));
            x.read(In::table, t.out(Out::table));
            s.output(x.out(Out::out)).named("top");
        };
        let e = mr_core::CompiledPipeline::compile(&built(text), &lib).err().expect("refused");
        assert!(e.iter().any(|e| e.why == Why::TypeMismatch && ["`top`", "x.table", "`t`"].iter().all(|n| e.reason.contains(n))), "{e:?}");
    }
}

/// Open functions run where their caller runs: requiring a function their provider lacks, they are
/// given its default, or refused for want of one, by the API of the caller, whatever unit their
/// own node is in.
#[test]
fn open_functions_are_given_a_default_where_their_caller_runs() {
    let seen = Arc::new(Seen::default());
    let lib = library(&seen);
    if !gpu_opens(&lib) {
        return;
    }
    let made = |open_there: bool, reader_there: bool| {
        built(|s| {
            let gpu = s.unit(&["gpu"]);
            let n = s.add(Planted::Size).named("n");
            let t = s.add(Planted::PlainTable).named("t");
            let r = placed(s.add(Planted::Rests).named("r"), open_there.then_some(gpu));
            r.read(In::of, t.out(Out::table));
            let x = placed(s.add(Planted::Reads).named("x"), reader_there.then_some(gpu));
            x.read(In::size, n.out(Out::size));
            x.read(In::table, r.out(Out::table));
            s.output(x.out(Out::out)).named("out");
        })
    };
    for open_there in [true, false] {
        let e = mr_core::CompiledPipeline::compile(&made(open_there, true), &lib).err();
        let e = e.unwrap_or_else(|| panic!("called on the GPU, its node instance there: {open_there}: not refused"));
        let named = ["`rest`", "r.of", "`t`", apis().1];
        assert_eq!(e.iter().filter(|e| e.why == Why::TypeMismatch && named.iter().all(|n| e.reason.contains(n))).count(), 1, "{e:?}");
        let mut p = mr_core::CompiledPipeline::compile(&made(open_there, false), &lib).unwrap_or_else(|e| panic!("called on the CPU, its node instance on the GPU: {open_there}: {e:?}"));
        assert_eq!(stored_words(&mut p)["out"], vec![0; N as usize], "called on the CPU, its node instance on the GPU: {open_there}");
    }
}

/// The empty table: 0 everywhere; it says so of `zero` if told to.
struct NoValues(bool);

impl Table for NoValues {
    fn get(&self, _: u32) -> u32 {
        0
    }
    fn zero(&self, _: u32, _: u32) -> bool {
        self.0
    }
}

/// `port`, its type stating an empty value whose text code defines `get` (and, if `zero`,
/// `zero`), naming `zero` where it does not define it.
fn with_empty(port: Port, zero: bool) -> Port {
    static CODE: OnceLock<[[(&'static str, &'static str); 1]; 2]> = OnceLock::new();
    let code = CODE.get_or_init(|| {
        [
            [(apis().1, "// Not defined here: $self.value.zero(lo, hi).\nfn $self.value.get(k: u32) -> u32 { return 0u; }\n")],
            [(apis().1, "fn $self.value.get(k: u32) -> u32 { return 0u; }\nfn $self.value.zero(lo: u32, hi: u32) -> bool { return true; }\n")],
        ]
    });
    port.empty(match zero {
        true => mr_core::Empty { native: || Box::new(Arc::new(NoValues(true)) as TableValue), code: &code[1], offers: &["zero"] },
        false => mr_core::Empty { native: || Box::new(Arc::new(NoValues(false)) as TableValue), code: &code[0], offers: &[] },
    })
}

/// `node` with the type of its tables stating an empty value ([`with_empty`]).
fn late<const ZERO: bool>(node: Node) -> Node {
    let port = |p: Port| if p.ty == table("").ty { with_empty(p, ZERO) } else { p };
    Node {
        inputs: node.inputs.into_iter().map(port).collect(),
        outputs: node.outputs.into_iter().map(port).collect(),
        ..node
    }
}

/// The optional functions an empty value defines are those its type says it does, whatever its
/// code's text: in a run with no value yet the others are the type's (here its default, which
/// cannot say; its own, that of the code, says yes).
#[test]
fn an_empty_value_offers_what_its_type_says() {
    let seen = Arc::new(Seen::default());
    let mut lib = library(&seen);
    lib.nodes_mut().extend([
        (Planted::LateFast.name(), mr_core::node_maker({ let seen = seen.clone(); move || late::<false>(fast_table(seen.clone())) })),
        (Planted::LateZeros.name(), mr_core::node_maker(|| late::<false>(zeros()))),
        (Planted::ZeroFast.name(), mr_core::node_maker({ let seen = seen.clone(); move || late::<true>(fast_table(seen.clone())) })),
        (Planted::ZeroZeros.name(), mr_core::node_maker(|| late::<true>(zeros()))),
    ]);
    let gpu = gpu_opens(&lib);
    let own: Vec<u32> = (0..N).map(|k| !DATA.iter().enumerate().any(|(j, &v)| v != 0 && (k..k + 4).contains(&(j as u32))) as u32).collect();
    let (late, zero) = ([Planted::LateFast, Planted::LateZeros], [Planted::ZeroFast, Planted::ZeroZeros]);
    for (on_gpu, parts, empty) in [(false, late, 0), (false, zero, 1), (true, late, 0), (true, zero, 1)] {
        if on_gpu && !gpu {
            continue;
        }
        let text = |s: &Pipeline| {
            let gpu = on_gpu.then(|| s.unit(&["gpu"]));
            let n = s.add(Planted::Size).named("n");
            let t = placed(s.add(parts[0]).named("t"), gpu);
            let z = placed(s.add(parts[1]).named("z"), gpu);
            z.read(In::size, n.out(Out::size));
            z.read(In::table, t.out(Out::table)).late();
            s.output(z.out(Out::out)).named("zeros");
        };
        let parts = format!("{parts:?}, on the GPU: {on_gpu}");
        let mut p = mr_core::CompiledPipeline::compile(&built(text), &lib).unwrap_or_else(|e| panic!("{parts}: {e:?}"));
        assert_eq!(stored_words(&mut p)["zeros"], vec![empty; N as usize], "{parts}: the first run, the empty value's");
        assert_eq!(stored_words(&mut p)["zeros"], own, "{parts}: the provider's own of the run before");
    }
}

/// A function required of a provider offering it, over a late edge whose type's empty value lacks it:
/// refused where the type has no default for the runs holding that value, and only there.
#[test]
fn an_empty_value_lacking_what_is_required_is_refused_without_a_default() {
    let seen = Arc::new(Seen::default());
    let mut lib = library(&seen);
    let full = move || {
        let c = late::<false>(fast_table(seen.clone()));
        Node { outputs: c.outputs.into_iter().map(|p| p.offers("top")).collect(), ..c }
    };
    lib.nodes_mut().extend([
        (Planted::Full.name(), mr_core::node_maker(full)),
        (Planted::LateRests.name(), mr_core::node_maker(|| late::<false>(rests("top")))),
        (Planted::LateReads.name(), mr_core::node_maker(|| late::<false>(reads()))),
    ]);
    for is_late in [false, true] {
        let text = |s: &Pipeline| {
            let r = s.add(Planted::LateRests).named("r");
            let edge = r.read(In::of, s.add(Planted::Full).named("t").out(Out::table));
            if is_late {
                edge.late();
            }
            let x = s.add(Planted::LateReads).named("x");
            x.read(In::size, s.add(Planted::Size).named("n").out(Out::size));
            x.read(In::table, r.out(Out::table));
            s.output(x.out(Out::out)).named("out");
        };
        let said = match mr_core::CompiledPipeline::compile(&built(text), &lib) {
            Ok(_) => String::new(),
            Err(e) => format!("{e:?}"),
        };
        assert_eq!(said.contains("requires `top` of r.of, which its type's empty value"), is_late, "{said}");
        assert_eq!(said.is_empty(), !is_late, "{said}");
    }
}

/// Code choosing by lines `$if`, `$else`, `$end`: kept and left out as offered, nested.
#[test]
fn text_code_is_chosen_by_what_is_offered() {
    let src = "a\n$if x.f\nb\n  $if x.g\nc\n  $else\nd\n  $end\n$else\ne\n$end\nz\n";
    let ch = |f: bool, g: bool| mr_core::chosen_code(src, |i, n| i == "x" && ((n == "f" && f) || (n == "g" && g))).unwrap();
    assert_eq!(ch(true, true), "a\nb\nc\nz\n");
    assert_eq!(ch(true, false), "a\nb\nd\nz\n");
    assert_eq!(ch(false, true), "a\ne\nz\n");
    for bad in ["$if x.f\n", "$else\n", "$end\n", "$if x\n$end\n", "$if x.f\n$else\n$else\n$end\n"] {
        assert!(mr_core::chosen_code(bad, |_, _| true).is_err(), "{bad:?}");
    }
}

/// Lines between `$each LIST` and its `$end` are repeated per member, `#` its number, the choices
/// in them made per member; a block in another, or one not ended, is refused.
#[test]
fn text_code_is_repeated_per_member_of_a_list() {
    let made = |src: &str, numbers: &[usize]| mr_core::chosen(src, |i, _| i == "x.4", |_| true, |_, _| false, |l| if l == "x" { numbers.to_vec() } else { vec![] }, |_| None);
    let src = "a\n$each x\nv# of x.#\n$if x.#.f\nf#\n$else\ng\n$end\n$end\n$with s\nz\n$end\n";
    assert_eq!(made(src, &[1, 4]).unwrap(), "a\nv1 of x.1\ng\nv4 of x.4\nf4\nz\n");
    assert_eq!(made(src, &[]).unwrap(), "a\nz\n");
    for bad in ["$each x\na\n", "$each x\n$each y\n$end\n$end\n", "$with s\n$each x\n$end\n$end\n", "$each x\n$else\n$end\n"] {
        assert!(made(bad, &[0]).is_err(), "{bad:?}");
    }
}

const SCREEN: [u32; 2] = [160, 100];

/// Two runs of `g`'s image (the world arrives on the first).
fn images(lib: &Library, g: &BuiltPipeline, options: Options) -> (mr_core::CompiledPipeline, Vec<Image>) {
    let mut p = mr_core::CompiledPipeline::compile_with(g, lib, options).unwrap_or_else(|e| panic!("{e:?}"));
    let images = (0..2)
        .map(|_| {
            let _ = mr_parts::set_size(&mut p, SCREEN);
            let out = p.next_values().unwrap_or_else(|f| panic!("{f}"));
            mr_parts::images(&out, Some(SCREEN)).into_iter().find(|(n, _)| n == "image").unwrap().1
        })
        .collect();
    (p, images)
}

/// The library's walk over a storage offering `empty` and one not
/// ([`mr_testing::storages_with_and_without`]), on the CPU and the GPU, fused and not:
/// every image equals that of the plain pipeline as stated, unfused; the edge into the walk says
/// which code was chosen; on the GPU the walk's code asks `empty` only where offered.
#[test]
fn the_walk_skips_empty_cubes_only_where_its_storage_offers_it() {
    let _keep = mr_core::Keep::new();
    let seen = Arc::new(Seen::default());
    let mut lib = library(&seen);
    let spine = pipeline_fed("plain");
    // The spine's storage, saying of no box that it is empty.
    let mut silent = lib.node(&mr_testing::storage(&spine).node).expect("listed");
    let volume = silent.outputs.iter_mut().find(|o| o.name == "volume").expect("its volume");
    volume.offers.retain(|&f| f != "empty" && f != "empty_side");
    lib.nodes_mut().push(("silent", mr_core::node_maker(move || silent.clone())));
    let (_, shipped) = images(&lib, &spine, Options { fuse: false, ..Options::default() });
    let storages = mr_testing::storages_with_and_without(&lib, &spine, "empty", &[apis().0, apis().1]);
    let gpu = gpu_opens(&lib);
    for (on_gpu, store, fuse) in [false, true].into_iter().flat_map(|d| storages.map(|s| [(d, s, true), (d, s, false)])).flatten() {
        if on_gpu && !gpu {
            continue;
        }
        let mut g = spine.clone();
        let store_id = mr_testing::storage(&g).id.clone();
        g.instances.iter_mut().find(|n| n.id == store_id).unwrap().node = store.into();
        if on_gpu {
            mr_testing::on_gpu(&mut g, |n| ["walk", "prim", "shade"].contains(&n.id.as_str()));
        }
        let what = format!("{store}, on the GPU: {on_gpu}, fuse {fuse}");
        seen.recorded();
        let (p, got) = images(&lib, &g, Options { fuse, ..Options::default() });
        let sources = seen.recorded();
        for (f, image) in got.iter().enumerate() {
            assert_eq!(image.matching(&shipped[f]), 1.0, "{what}, run {f}");
        }
        let offered = store == storages[0];
        let how = if offered { Given::Own } else { Given::Without };
        let empty: Vec<FnGiven> = given(&p, "store.volume -> walk.volume").into_iter().filter(|f| f.name == "empty").collect();
        assert_eq!(empty, vec![FnGiven { name: "empty", how }], "{what}");
        let walks: Vec<&String> = sources.iter().filter(|s| s.contains("_query__cast(")).collect();
        assert_eq!(walks.is_empty(), !on_gpu, "{what}: the walk's shader recorded");
        for s in walks {
            // A call, not the storage's own definition beside the walk's code.
            let asks = s.lines().any(|l| l.contains("_volume__empty(") && !l.trim_start().starts_with("fn "));
            assert_eq!(asks, offered, "{what}: the walk asks `empty` only where offered");
        }
    }
}

/// The node instance of every node whose code chooses by what its inputs offer is of one type
/// whatever they offer (none of those functions, each alone, all), so its code is built once,
/// not once per combination (a function more would double it).
#[test]
fn a_node_choosing_by_what_is_offered_is_one_type_for_every_offer() {
    let mut choosing = 0;
    for (name, make) in mr_parts::library().nodes() {
        let c = make();
        let by: Vec<(usize, &'static str)> = c.inputs.iter().enumerate()
            .flat_map(|(i, p)| p.uses.iter().filter(|(_, u)| *u == mr_core::Use::Chooses).map(move |&(f, _)| (i, f)))
            .collect();
        if by.is_empty() {
            continue;
        }
        choosing += 1;
        let made = |offered: Vec<(usize, &'static str)>| {
            let knobs = mr_core::Knobs { offered, ..mr_core::Knobs::checked(&c) };
            mr_core::AsAny::as_any(&*(c.new)(&knobs)).type_id()
        };
        let none = made(vec![]);
        for offered in by.iter().map(|&f| vec![f]).chain([by.clone()]) {
            assert_eq!(made(offered.clone()), none, "node `{name}`: another type of node where {offered:?} is offered");
        }
    }
    assert!(choosing > 0, "no node chooses by what its inputs offer");
}
