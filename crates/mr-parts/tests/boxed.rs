//! A pipeline as a box (`mr_parts::boxed`, the crate `mr-box`). A program that knows only the
//! interface (`mr-box`'s example `host`, which links nothing of the library) loads the file built of
//! a source, reads its listing, gives it a view and a world and takes the picture: bit for bit what
//! the pipeline asked directly gives here, on the host and on a GPU, where a value taken on the
//! device is not read back. A box of another key, a port it has not, a value of another type, one
//! that is no whole elements, a configuration it does not know and a crash inside are each refused
//! with the reason, and the host goes on, with the same box or one opened anew. Every value given
//! is let go of once, taken or refused; one taken stays as it was while it is held, and its memory
//! is the pipeline's again after.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use mr_box::{DEVICE, HOST, Loaded, Refused, Side, Value};
use mr_core::{CompiledPipeline, InputValue, Options, pipeline::{Assembled, Build, Builder, Settings, chain::Chain}};
use mr_parts::{boxed, host};
use mr_testing::{Scratch, sized, unopened};

#[path = "sources/boxed.rs"]
mod native;
#[path = "sources/boxed_on_gpu.rs"]
mod on_gpu;

const SIZE: [u32; 2] = [64, 48];
const OTHER: [u32; 2] = [40, 30];
/// Every value made of everything given before.
const GIVEN: &str = "deterministic=1";

fn options() -> Options {
    Options::default().with_word(GIVEN).unwrap()
}

/// `a` compiled as its box compiles it; `None` where its devices do not open here.
fn compiled(a: &Assembled) -> Option<CompiledPipeline> {
    match CompiledPipeline::compile_with(&a.pipeline, &a.library, options()) {
        Ok(p) => Some(p),
        Err(e) if unopened(&e) => {
            eprintln!("SKIPPED: {e:?}");
            None
        }
        Err(e) => panic!("{e:?}"),
    }
}

/// What `p` gives for `inputs`: each output's name and words.
fn direct(p: &mut CompiledPipeline, inputs: Vec<InputValue>) -> Vec<(String, Vec<u32>)> {
    inputs.into_iter().for_each(|(name, element, words)| p.set_input(&name, &element, words).unwrap());
    p.next_values().unwrap().into_iter().map(|o| (o.name, o.words.to_vec())).collect()
}

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_ne_bytes()).collect()
}

/// The box of the source `name`.
fn file(name: &str) -> PathBuf {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sources").join(name);
    host::build_box(&source).unwrap_or_else(|d| panic!("{d:?}")).file
}

/// What the program knowing only the interface says, a line for each of `steps` and its last, of
/// the box `file`, whose libraries lie in `beside`.
fn hosted(file: &Path, beside: &Path, steps: &[String]) -> Vec<String> {
    let name = format!("examples/host{}", env::consts::EXE_SUFFIX);
    let exe = env::current_exe().unwrap();
    let program = exe.ancestors().map(|d| d.join(&name)).find(|p| p.is_file()).expect("the example `host` beside the tests");
    // Not the libraries of this test, which cargo names to what it runs: the box has its own.
    let std = Command::new(mr_parts::libraries::rustc()).args(["--print", "target-libdir"]).output().unwrap().stdout;
    let std = PathBuf::from(String::from_utf8(std).unwrap().trim());
    let var = if cfg!(windows) { "PATH" } else if cfg!(target_os = "macos") { "DYLD_FALLBACK_LIBRARY_PATH" } else { "LD_LIBRARY_PATH" };
    let places = env::join_paths([std.as_path(), beside]).unwrap();
    let ran = Command::new(program).arg(file).args(steps).env(var, places).output().unwrap();
    let said: Vec<String> = String::from_utf8(ran.stdout).unwrap().lines().map(String::from).collect();
    assert!(!said.is_empty(), "{}: {}", ran.status, String::from_utf8_lossy(&ran.stderr));
    said
}

/// `inputs` written to files of `dir`, and the steps giving them.
fn puts(dir: &Path, inputs: &[InputValue], of: &str) -> Vec<String> {
    let put = |(name, _, words): &InputValue| {
        let file = dir.join(format!("{of}-{name}"));
        fs::write(&file, bytes(words)).unwrap();
        format!("put {name} {}", file.display())
    };
    inputs.iter().map(put).collect()
}

#[test]
fn a_program_knowing_only_the_interface_takes_the_picture_and_goes_on_after_each_refusal() {
    let a = mr_parts::assembled(|s| native::Renderer.build(s)).unwrap();
    let (first, second) = (sized(&a.pipeline, SIZE), mr_parts::sized(&a.pipeline, OTHER).unwrap());
    let mut p = compiled(&a).unwrap();
    let want = [direct(&mut p, first.clone()), direct(&mut p, second.clone())];
    assert_ne!(want[0][0].1.len(), want[1][0].1.len());

    let dir = Scratch::new("boxed");
    let at = |name: &str| dir.join(name).display().to_string();
    let file = file("boxed.rs");
    let beside = file.parent().unwrap();
    let all = puts(&dir, &first, "first");
    let again = puts(&dir, &second, "second");
    fs::write(dir.join("part"), [0; 4]).unwrap();
    let ports = boxed::ports(&a.pipeline, &a.library).unwrap();
    let element = |name: &str| ports.iter().find(|p| p.name == name).unwrap().words;
    assert!(element("view") > 1);
    let world = &first.iter().find(|i| i.0 != "view").unwrap().0;

    // Each step with the lines it is to say.
    let refused = |why: Refused| vec![format!("refused: {why}")];
    let taken = |run: usize, [w, h]: [u32; 2], words: &[u32]| vec![format!("taken: host, run {run}, [{w}, {h}], {} bytes", 4 * words.len())];
    let one = |line: &str| vec![line.to_string()];
    let mut steps: Vec<(String, Vec<String>)> = vec![
        ("list".into(), mr_box::listing(&Ok(ports.clone())).lines().map(String::from).collect()),
        ("open nothing=1".into(), vec![]),
        (format!("open {GIVEN}"), one("open")),
    ];
    let put = |steps: &mut Vec<(String, Vec<String>)>, all: &[String]| steps.extend(all.iter().map(|s| (s.clone(), one("put"))));
    put(&mut steps, &all);
    steps.extend([
        (format!("take image host {}", at("one")), taken(1, SIZE, &want[0][0].1)),
        (format!("put 999 {}", at("part")), refused(Refused::NoPort)),
        ("take 0 host".into(), refused(Refused::NoPort)),
        (format!("put view {} {world}", at("first-view")), refused(Refused::WrongType)),
        (format!("put view {}", at("part")), refused(Refused::WrongValue)),
    ]);
    put(&mut steps, &again);
    steps.extend([
        (format!("take image host {}", at("two")), taken(2, OTHER, &want[1][0].1)),
        ("set handed.crash 1".into(), one("set")),
        ("take image host".into(), refused(Refused::Failed)),
        ("set handed.crash 0".into(), refused(Refused::Failed)),
        (format!("open {GIVEN}"), one("open")),
    ]);
    put(&mut steps, &all);
    steps.push((format!("take image host {}", at("three")), taken(1, SIZE, &want[0][0].1)));
    // Three put besides the inputs' own, all refused: the one of no port, of no type, of no value.
    let given = 2 * all.len() + again.len() + 3;

    let said = hosted(&file, beside, &steps.iter().map(|s| s.0.clone()).collect::<Vec<_>>());
    let mut lines = said.iter();
    for (step, want) in &steps {
        if want.is_empty() {
            let why = lines.next().unwrap();
            assert!(why.starts_with("refused: ") && why.contains("nothing"), "{step}: {why}");
            continue;
        }
        let got: Vec<&String> = lines.by_ref().take(want.len()).collect();
        assert_eq!(got, want.iter().collect::<Vec<_>>(), "{step}, of {said:#?}");
    }
    assert_eq!(lines.collect::<Vec<_>>(), [&format!("let go of {given} of {given}")]);
    for (file, want) in [("one", &want[0]), ("two", &want[1]), ("three", &want[0])] {
        assert!(fs::read(dir.join(file)).unwrap() == bytes(&want[0].1), "{file}: the picture, bit for bit");
    }

    // The same file with another key: refused before anything else of it is used. And no box at all.
    let mut changed = fs::read(&file).unwrap();
    let key = mr_box::KEY.to_ne_bytes();
    let places: Vec<usize> = changed.windows(8).enumerate().filter(|w| w.1 == key).map(|w| w.0).collect();
    assert!(!places.is_empty(), "its key stands in it");
    places.iter().for_each(|&k| changed[k] ^= 1);
    let other = dir.join(file.file_name().unwrap());
    fs::write(&other, changed).unwrap();
    let said = hosted(&other, beside, &["list".into()]);
    assert!(said.len() == 1 && said[0].contains(&format!("not of {:016x}", mr_box::KEY)), "{said:?}");
    let said = hosted(&dir.join("part"), beside, &[]);
    assert!(said.len() == 1 && said[0].starts_with("refused: "), "{said:?}");
}

/// The words of a value on the device, read back by the library's own back end there.
fn read_back(value: &Value) -> Vec<u32> {
    // SAFETY: of a box of this library.
    let buffer = unsafe { boxed::buffer(value) }.expect("on the device");
    let library = mr_parts::library();
    // The API whose buffers are not the host's.
    let (_, api) = library.apis().iter().find(|(_, a)| !a.facts.native).expect("an API of devices");
    let device = (api.reaches)().first().expect("a device").device;
    (api.open)(device).unwrap().download(&buffer, value.len() / 4)
}

#[test]
fn a_box_on_a_gpu_gives_its_picture_there_and_as_words() {
    let a = mr_parts::assembled(|s| on_gpu::Renderer.build(s)).unwrap();
    let Some(mut p) = compiled(&a) else { return };
    let inputs = sized(&a.pipeline, SIZE);
    let want = direct(&mut p, inputs.clone());
    let words = |name: &str| &want.iter().find(|o| o.0 == name).unwrap().1;
    let read = p.downloaded();

    let dir = Scratch::new("boxed-on-gpu");
    let file = file("boxed_on_gpu.rs");
    let mut steps = vec![format!("open {GIVEN}")];
    steps.extend(puts(&dir, &inputs, "in"));
    let image = dir.join("image").display().to_string();
    let hits = dir.join("hits").display().to_string();
    steps.extend([format!("take image host {image}"), format!("take hits host {hits}"), "take image device".into(), "take image device".into()]);
    let said = hosted(&file, file.parent().unwrap(), &steps);
    let len = 4 * words("image").len();
    let there = |k: usize, form: &str, run: usize| assert_eq!(said[k], format!("taken: {form}, run {run}, {SIZE:?}, {len} bytes"), "{said:#?}");
    let k = steps.len();
    there(k - 4, "host", 1);
    assert!(said[k - 3].starts_with("taken: host, run 1,"), "one run gives both: {said:#?}");
    there(k - 2, "device", 2);
    there(k - 1, "device", 3);
    assert!(fs::read(image).unwrap() == bytes(words("image")) && fs::read(hits).unwrap() == bytes(words("hits")));

    // In this process, where the pipeline inside says what it read back.
    let ports = boxed::ports(&a.pipeline, &a.library).unwrap();
    let place = |name: &str| ports.iter().position(|p| p.name == name).unwrap() as u32;
    let (image, of) = (place("image"), |k: u32| ports[k as usize].of());
    let running = boxed::around(compiled(&a).unwrap(), ports.clone()).unwrap();
    let give = |size: [u32; 2], all: bool| {
        let given = if all { sized(&a.pipeline, size) } else { mr_parts::sized(&a.pipeline, size).unwrap() };
        given.into_iter().for_each(|(name, _, words)| running.put(place(&name), Value::words(words, of(place(&name)))).unwrap());
    };
    let downloaded = || boxed::inside(&running, |p| p.downloaded()).unwrap();
    give(SIZE, true);
    let first = running.take(image, DEVICE, true).unwrap().unwrap();
    assert_eq!((first.form(), first.run(), first.bytes().is_none()), (DEVICE, 1, true));
    let all = 4 * (words("image").len() + words("hits").len());
    assert!(read >= all && downloaded() < 4 * words("image").len(), "neither the picture nor the hits, which nobody took, read back: {} of {read}", downloaded());
    assert_eq!(&read_back(&first), words("image"));
    // Held, it stays as it was though the pipeline runs on; let go of, its maker alone has it.
    give([48, 64], false);
    let second = running.take(image, DEVICE, true).unwrap().unwrap();
    assert_ne!(read_back(&second), *words("image"));
    assert_eq!(&read_back(&first), words("image"), "held");
    // SAFETY: of a box of this library.
    let buffer = unsafe { boxed::buffer(&first) }.unwrap();
    let held = Arc::strong_count(&buffer);
    drop(first);
    assert_eq!(Arc::strong_count(&buffer), held - 1, "let go of once");
}

/// A vector of words that counts its drops.
struct Counted(Vec<u32>, Arc<AtomicUsize>);

impl AsRef<[u32]> for Counted {
    fn as_ref(&self) -> &[u32] {
        &self.0
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.1.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn a_value_is_let_go_of_once_and_stays_as_it_was_until_then() {
    let a = mr_parts::assembled(|s| native::Renderer.build(s)).unwrap();
    let ports = boxed::ports(&a.pipeline, &a.library).unwrap();
    let place = |side: Side, name: &str| ports.iter().position(|p| p.side == side && p.name == name).unwrap() as u32;
    let running = boxed::around(compiled(&a).unwrap(), ports.clone()).unwrap();
    let let_go = Arc::new(AtomicUsize::new(0));
    let mut given = 0;
    let mut put = |port: u32, words: Vec<u32>, of: u64| {
        let answer = running.put(port, Value::words(Counted(words, let_go.clone()), of));
        given += 1;
        assert_eq!(let_go.load(Ordering::Relaxed), given, "let go of once as the call returns: {answer:?}");
        answer
    };
    let image = place(Side::Out, "image");
    let view = place(Side::In, "view");
    let of = |k: u32| ports[k as usize].of();
    assert!(matches!(running.take(image, HOST, false), Ok(None)), "nothing made yet, and none asked to be");
    for (name, _, words) in sized(&a.pipeline, SIZE) {
        let k = place(Side::In, &name);
        assert_eq!(put(k, words, of(k)), Ok(()));
    }
    assert_eq!(put(image, vec![0], of(image)), Err(Refused::NoPort));
    assert_eq!(put(view, vec![0], of(image)), Err(Refused::WrongType));
    assert_eq!(put(view, vec![0], of(view)), Err(Refused::WrongValue));
    assert!(matches!(running.take(image, 7, true), Err(Refused::WrongType)), "a form there is not");

    let first = running.take(image, HOST, true).unwrap().unwrap();
    assert!(matches!(running.take(image, HOST, false), Ok(None)), "taken already");
    let was = first.as_words().unwrap().to_vec();
    for (name, _, words) in mr_parts::sized(&a.pipeline, [48, 64]).unwrap() {
        let k = place(Side::In, &name);
        assert_eq!(put(k, words, of(k)), Ok(()));
    }
    let second = running.take(image, HOST, true).unwrap().unwrap();
    assert_eq!((first.run(), second.run(), first.extent(), second.extent()), (1, 2, SIZE, [48, 64]));
    assert!(first.as_words().unwrap() == was && second.as_words().unwrap() != was, "held, it stays");

    // It crashes on another thread than the one that opened it; what was taken before stays.
    let crash = place(Side::Knob, "handed.crash");
    assert_eq!(running.put(crash, Value::number(1.0)), Ok(()));
    let crashed = std::thread::scope(|s| s.spawn(|| running.take(image, HOST, true).map(|_| ())).join().unwrap());
    assert_eq!(crashed, Err(Refused::Failed));
    assert_eq!(put(view, vec![0], of(view)), Err(Refused::Failed));
    drop(running);
    assert_eq!(first.as_words().unwrap(), was, "the box closed");
}

/// A box holds the chain of post effects as the builder inserts it: of a pipeline whose picture is
/// of another size than its view, the step bringing it there.
#[test]
fn a_box_is_built_with_the_step_closing_the_chain() {
    struct Half;
    impl boxed::Source for Half {
        fn builder() -> Builder {
            let (library, pipeline) = mr_testing::scaled::scaled(&mr_testing::pipeline_fed("plain"), 0.5);
            Builder::of(pipeline, library)
        }
    }
    static HALF: boxed::Interface = boxed::interface::<Half>();
    let a = <Half as boxed::Source>::builder().build(&Settings::default(), Some(&Chain::default())).unwrap();
    assert_eq!((a.chained.len(), &a.unchained), (1, &None));
    let of = Loaded::by(&HALF).unwrap();
    assert_eq!(of.ports, boxed::ports(&a.pipeline, &a.library).unwrap());
    let mut p = compiled(&a).unwrap();
    let inputs = sized(&a.pipeline, SIZE);
    let want = direct(&mut p, inputs.clone());
    let running = of.open(GIVEN).unwrap();
    for (name, _, words) in inputs {
        let k = of.port(Side::In, &name).unwrap();
        running.put(k, Value::words(words, of.ports[k as usize].of())).unwrap();
    }
    let image = running.take(of.port(Side::Out, "image").unwrap(), HOST, true).unwrap().unwrap();
    assert_eq!(image.extent(), SIZE, "the view's size");
    assert!(image.as_words().unwrap() == want.iter().find(|o| o.0 == "image").unwrap().1);
}

/// The bytes a box may read, counting how often it did.
struct Kept(Vec<u8>, Arc<AtomicUsize>);

impl mr_box::Bytes for Kept {
    fn size(&self) -> u64 {
        self.0.len() as u64
    }
    fn read(&self, at: u64, into: &mut [u8]) -> bool {
        self.1.fetch_add(1, Ordering::Relaxed);
        into.copy_from_slice(&self.0[at as usize..][..into.len()]);
        true
    }
}

/// A node instance in a box reads its file through whoever opened the box; opened by one lending no
/// such file, the box does not open, and says which.
#[test]
fn a_box_reads_a_file_whoever_opens_it_lends() {
    struct Reads;
    impl boxed::Source for Reads {
        fn builder() -> Builder {
            let lib = mr_parts::library();
            Builder::of(crate::world_inside::kept(&lib), lib)
        }
    }
    static READS: boxed::Interface = boxed::interface::<Reads>();
    let of = Loaded::by(&READS).unwrap();
    let why = of.open(GIVEN).err().expect("no file");
    assert!(why.contains("`kept.cells`"), "{why}");
    let bytes = crate::world_inside::file(&crate::world_inside::cells());
    let read = Arc::new(AtomicUsize::new(0));
    let counted = read.clone();
    let lends = move |name: &str| (name == "kept.cells").then(|| mr_box::File::owning(Kept(bytes.clone(), counted.clone())));
    let running = of.open_lending(GIVEN, Box::new(lends)).unwrap();
    let a = <Reads as boxed::Source>::builder().build(&Settings::default(), None).unwrap();
    for (name, _, words) in sized(&a.pipeline, SIZE) {
        let k = of.port(Side::In, &name).unwrap();
        running.put(k, Value::words(words, of.ports[k as usize].of())).unwrap();
    }
    let image = of.port(Side::Out, "image").unwrap();
    let seen = || running.take(image, HOST, true).unwrap().unwrap().as_words().unwrap().to_vec();
    let first = seen();
    // The world is of a section of its own: a picture made before it came shows the sky alone.
    let shown = (0..200).map(|_| seen()).any(|now| now != first || now.chunks(3).any(|c| c != &now[..3]));
    assert!(shown, "no world");
    assert_eq!(read.load(Ordering::Relaxed), 1, "read once");
}

/// A box opened from another is refused, and so is a file around no pipeline.
#[test]
fn a_box_of_no_pipeline_says_why() {
    struct Nothing;
    impl boxed::Source for Nothing {
        fn builder() -> Builder {
            panic!("no pipeline")
        }
    }
    static NOTHING: boxed::Interface = boxed::interface::<Nothing>();
    let why = Loaded::by(&NOTHING).err().unwrap();
    assert!(why.contains("crashed: no pipeline"), "{why}");
    struct Native;
    impl boxed::Source for Native {
        fn builder() -> Builder {
            Builder::new(|_| mr_parts::assembled(|s| native::Renderer.build(s)))
        }
    }
    static NATIVE: boxed::Interface = boxed::interface::<Native>();
    let running = Loaded::by(&NATIVE).unwrap().open("").unwrap();
    let lends: Box<mr_box::Lends> = Box::new(|_| None);
    let mut why = std::mem::MaybeUninit::uninit();
    // SAFETY: the box is open, `lends` stands, and `why` has room for a value, written where none
    // opens.
    let why = unsafe {
        assert!((NATIVE.open)(mr_box::Host::lending(&lends), mr_box::Text::of(""), running.inside().1, why.as_mut_ptr()).is_null());
        why.assume_init()
    };
    assert!(why.as_text().contains("`from`"), "{}", why.as_text());
}
