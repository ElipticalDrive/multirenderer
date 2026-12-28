//! A renderer's source built and run: a host, a small Rust project made for the source, links
//! it and the workspace's crates, instantiates its struct of the fixed name
//! ([`RENDERER`]) and serves it as a worker process ([`serve`]).
//!
//! The sources of a directory may also share one host ([`build_all`]): one build of them all.
//!
//! One host per source file and set of features, under `<target>/hosts/` (`<name>-<hash of its
//! path and features>/`, holding `Cargo.toml`, `build.rs` and `main.rs`), all built into target
//! directories of their own there (`<target>/hosts/target`, apart from the workspace's, whose
//! lock a running build or test holds) by cargo, incrementally, in the profile this library was
//! built in. The host's manifest takes the workspace's patches and profiles, and its build
//! script runs the workspace's, so it builds as
//! the workspace's own programs do. Its files are written only where they change, so a host
//! built once is not built again until its source is. It builds the library with the features
//! this one was built with, a target directory per set of them (`target` with none,
//! `target-A+B` with A and B), as a far machine running it is held to them.
//!
//! On Windows, which lets no file in use be written, a host runs from a copy of its program and of
//! the shared libraries beside it, so a source or the library may be changed and built while it runs.
//!
//! What the nodes a source defines run is derived by its host's build as the library's
//! build derives it of a renderer of `pipelines/` ([`Own`]): the source's file is a part
//! (`source/NAME.rs`), running what it names; so a far machine running a host's program states
//! its own nodes' code as a shipped program's does ([`mr_core::far::identity`]). Asked
//! [`FAR`], a host's program serves as a far machine ([`main`], [`far_side`]).
//!
//! Nodes of a source's own may be laid out as the library's are, in the directory of its stem
//! (`NAME/nodes/TYPE/`, `build/nodes.rs`), of the library's node types: the host's build finds them
//! and writes their module, which the source includes
//! (`mod nodes { include!(concat!(env!("OUT_DIR"), "/NAME.nodes.rs")); }`) and places from
//! (`s.own_instance("NODE", nodes::TYPE::NODE)`).
//!
//! Of one source may be built a box instead ([`build_box`]): a library any program loads
//! ([`crate::boxed`]), made in a directory of its own there as a host is (`box-NAME-HASH/`).
//!
//! A host is built ([`build`]), then started as a worker ([`start`]) compiling with the options
//! it is handed on its command line, as the workspace's own program takes them
//! ([`option_args`]). What it was built from, its source and every file cargo says it read, is
//! listed ([`Host::sources`]), so a caller watching them knows when to build it again.
//!
//! What cargo says of the build is read from its JSON messages: the compiler's diagnostics of
//! the host and its source each with its file, line and column ([`Diagnostic`]), and the errors of
//! any other crate built for it by that crate's name; a build that fails is reported so, never a
//! panic.
//!
//! The nodes a source defines ([`mr_core::Pipeline::own_instance`]) are added to the library
//! its host compiles with ([`crate::assembled`]), and the worker reports them ([`reported`]).
//! They meet the checks a library node meets, through the same functions, asked of the
//! host's program by its argument [`CHECK`] ([`check`]; in this process: [`checks`]); a
//! program's own node costs its own checks only.
use std::{
    env::consts::DLL_EXTENSION,
    fmt, fs,
    io::{BufReader, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use cargo_metadata::{CompilerMessage, Message, diagnostic::DiagnosticLevel};
use mr_core::{
    model::unstated,
    BuiltPipeline, Library, Options, CompiledPipeline, Worker,
    scoring::{self, Sampling},
    guard,
    known::StateReads,
    meta, on_disk,
    pipeline::{self, Assembled, Build, RENDERER, Settings},
    worker::{self, Reported},
};

use crate::libraries::made_of;

/// What the nodes a renderer's source defines run, as its host's build derives it of the
/// source by the library's rule ([`mr_core::far::Code`]): the source's part (`source/NAME.rs`),
/// its digest, and the parts it runs, its own first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Own {
    pub part: String,
    pub digest: String,
    pub runs: Vec<String>,
}

impl Own {
    /// `a` (a source's assembly, [`crate::assembled`]) with what it defines running
    /// this code.
    pub fn put(&self, a: &mut Assembled) {
        a.library.code_mut().parts.push((self.part.clone(), self.digest.clone()));
        a.running(&self.runs);
    }
}

/// This library's crate and the core's sources, as the build found them.
fn crates() -> (PathBuf, PathBuf) {
    let parts = Path::new(env!("CARGO_MANIFEST_DIR"));
    (parts.into(), parts.join("..").join("mr-core").join("src"))
}

/// What the nodes the renderer source `source` defines run ([`Own`]), derived now by the
/// rule its host's build follows: what a host built of it as it is now states.
pub fn derived(source: &Path) -> Own {
    let (parts, core) = crates();
    let found = crate::build_code::Parts::of(&parts, crate::KINDS, &core, &[source]);
    let (part, digest, runs) = crate::build_code::source(&found, source);
    Own { part, digest, runs }
}


/// What the compiler (or cargo) said of a build.
#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    /// An error, else a warning.
    pub error: bool,
    /// The file of its primary place; `None`: cargo's own, of no file.
    pub file: Option<PathBuf>,
    /// Its line and column, from 1.
    pub line: usize,
    pub column: usize,
    /// What it says.
    pub message: String,
}

/// `FILE:LINE:COLUMN: error: MESSAGE`.
impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some(file) = &self.file {
            write!(f, "{}:{}:{}: ", file.display(), self.line, self.column)?;
        }
        write!(f, "{}: {}", if self.error { "error" } else { "warning" }, self.message)
    }
}

/// A host built: its program and what the build warned of.
#[derive(Clone, Debug)]
pub struct Host {
    /// The renderer's source it links.
    pub source: PathBuf,
    pub program: PathBuf,
    pub warnings: Vec<Diagnostic>,
    /// Every file the program was built from, as cargo lists them beside it (its dep-info):
    /// the source, the files it includes, the library's; not those the build makes itself (in
    /// the hosts' directory: the host's crate, what its build script writes), so a build is
    /// no change of its sources.
    pub sources: Vec<PathBuf>,
}

impl Host {
    /// The name its program knows its renderer by: its source's, without the extension.
    pub fn renderer(&self) -> String {
        stem(&self.source)
    }

    /// Its program, to serve its renderer.
    fn started(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.env(SERVED, self.renderer());
        // The host finds its own libraries (its runpath, or beside it); those a caller run by cargo
        // is told of are the workspace's builds, of other symbols.
        command.env_remove("LD_LIBRARY_PATH").env_remove("DYLD_FALLBACK_LIBRARY_PATH");
        command
    }
}

/// The environment variable naming the renderer a host's program is started for
/// ([`Host::renderer`]); not set, the program's only one.
const SERVED: &str = "MR_HOST_RENDERER";

/// The name of the file or directory `path`, without the extension.
fn stem(path: &Path) -> String {
    path.file_stem().map_or("renderer".into(), |s| s.to_string_lossy().to_string())
}

/// The files the dep-info file `path` lists ([`listed`]); none where it cannot be read.
fn dep_info(path: &Path) -> Vec<PathBuf> {
    listed(&fs::read_to_string(path).unwrap_or_default())
}

/// The files the first line of the dep-info `text` lists (`TARGET: FILE FILE ...`): a space in a
/// name has a backslash before it, and any other backslash is the name's own (a path of Windows).
fn listed(text: &str) -> Vec<PathBuf> {
    let Some((_, files)) = text.lines().next().and_then(|l| l.split_once(": ")) else { return vec![] };
    let (mut all, mut one) = (vec![], String::new());
    for piece in files.split(' ') {
        match piece.strip_suffix('\\') {
            Some(before) => one.push_str(&format!("{before} ")),
            None => {
                one.push_str(piece);
                all.push(PathBuf::from(std::mem::take(&mut one)));
            }
        }
    }
    all.retain(|f| !f.as_os_str().is_empty());
    all
}

/// The workspace's root, the target directory and the profile this library was built in, as
/// cargo lays out a build script's output (`<target>/<profile directory>/build/<crate>/out`).
fn workspace() -> (PathBuf, PathBuf, String) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).expect("the crate lies in crates/");
    let out = Path::new(env!("OUT_DIR"));
    let built = out.ancestors().find(|p| p.file_name().is_some_and(|n| n == "build")).and_then(Path::parent);
    let built = built.expect("OUT_DIR lies in <target>/<profile>/build");
    let dir = built.file_name().and_then(|n| n.to_str()).expect("a profile's directory is named in UTF-8");
    let profile = if dir == "debug" { "dev" } else { dir };
    (root.to_path_buf(), built.parent().expect("the profile's directory lies in the target").to_path_buf(), profile.into())
}

/// A word of a package's name made of `text`: its letters and digits, the rest `-`.
fn word(text: &str) -> String {
    text.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect()
}

/// A hash of `text` that does not change between builds (FNV-1a).
pub fn hash(text: &str) -> u64 {
    hash_of(text.as_bytes())
}

/// [`hash`] of `bytes`.
fn hash_of(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

/// The tables of the workspace's manifest `manifest` a host takes (patches and profiles), the
/// paths of its patches made absolute under `root`.
fn taken_tables(manifest: &str, root: &Path) -> String {
    let mut taken = String::new();
    let mut keep = false;
    for line in manifest.lines() {
        if line.starts_with('[') {
            keep = line.starts_with("[patch.") || line.starts_with("[profile.");
            taken.push('\n');
        }
        if keep {
            let line = match line.split_once("path = \"") {
                Some((before, rest)) if let Some((path, after)) = rest.split_once('"') && !Path::new(path).is_absolute() => {
                    format!("{before}path = {:?}{after}", root.join(path).display().to_string())
                }
                _ => line.to_string(),
            };
            taken.push_str(&line);
            taken.push('\n');
        }
    }
    taken
}

/// Writes `text` to `path` unless it holds it already.
fn write_changed(path: &Path, text: &str) -> Result<(), String> {
    if fs::read_to_string(path).is_ok_and(|t| t == text) {
        return Ok(());
    }
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// A failure of no file.
fn said(message: String) -> Vec<Diagnostic> {
    vec![Diagnostic { error: true, file: None, line: 0, column: 0, message }]
}

/// What is built of a pipeline's source.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Made {
    /// A program serving it ([`main_of`]).
    Host,
    /// A library any program loads ([`crate::boxed`]).
    Box,
}

/// A box built ([`crate::boxed`]).
#[derive(Clone, Debug)]
pub struct Boxed {
    /// Its file: it runs where it lies, beside the libraries it was built with.
    pub file: PathBuf,
    pub warnings: Vec<Diagnostic>,
}

/// Builds the box of the renderer source `source`, as [`build`] builds its host; its file, or every
/// diagnostic where it fails.
pub fn build_box(source: &Path) -> Result<Boxed, Vec<Diagnostic>> {
    let source = source.canonicalize().map_err(|e| said(format!("{}: {e}", source.display())))?;
    let made = built(&source, std::slice::from_ref(&source), Made::Box)?.remove(0);
    Ok(Boxed { file: made.program, warnings: made.warnings })
}

/// The host's build script: the workspace's (`root`'s `build.rs`), then what the nodes
/// each of `sources` defines run ([`Own`]), written beside its output as `own.rs` (`fn own(K)`),
/// where it changes; `of`: what the host is of.
fn build_script(root: &Path, of: &Path, sources: &[PathBuf]) -> String {
    let (parts, core) = crates();
    let [code, nodes] = ["code.rs", "nodes.rs"].map(|f| parts.join("build").join(f));
    let mut watched: Vec<PathBuf> = crate::KINDS.iter().chain(&["src", "pipelines"]).map(|k| parts.join(k)).collect();
    watched.push(core.clone());
    watched.extend(sources.iter().flat_map(|s| [s.clone(), s.with_extension("")]));
    let watched: Vec<String> = watched.iter().map(|p| p.display().to_string()).collect();
    format!(
        "//! The build script of the host of {of:?}, made by mr_parts::host: the workspace's,\n\
         //! then what the nodes each renderer there defines run.\n\
         #[path = {workspace:?}]\nmod workspace;\n#[allow(dead_code)]\n#[path = {code:?}]\nmod code;\n\
         #[allow(dead_code)]\n#[path = {nodes:?}]\nmod nodes;\n\n\
         use std::path::Path;\n\n\
         fn main() {{\n    workspace::main();\n\
         \x20   let (parts, core) = (Path::new({parts:?}), Path::new({core:?}));\n\
         \x20   let sources = {sources:?}.map(Path::new);\n\
         \x20   for watched in {watched:?} {{\n        if Path::new(watched).exists() {{\n            \
         println!(\"cargo::rerun-if-changed={{watched}}\");\n        }}\n    }}\n\
         \x20   let found = code::Parts::of(parts, &{kinds:?}, core, &sources);\n\
         \x20   let text = code::written_sources(&found, &sources);\n\
         \x20   let out = std::env::var(\"OUT_DIR\").unwrap();\n\
         \x20   sources.iter().for_each(|s| nodes::beside(s, parts, Path::new(&out)));\n\
         \x20   let own = Path::new(&out).join(\"own.rs\");\n\
         \x20   if std::fs::read_to_string(&own).ok().as_deref() != Some(text.as_str()) {{\n        \
         std::fs::write(&own, text).unwrap();\n    }}\n}}\n",
        workspace = root.join("build.rs"),
        kinds = crate::KINDS,
    )
}

/// Makes the host of the renderer source `source` (a `.rs` file defining [`RENDERER`]) and
/// builds it, the library with the features this one was built with; its program, or every
/// diagnostic where it fails.
pub fn build(source: &Path) -> Result<Host, Vec<Diagnostic>> {
    let source = source.canonicalize().map_err(|e| said(format!("{}: {e}", source.display())))?;
    let mut hosts = built(&source, std::slice::from_ref(&source), Made::Host)?;
    Ok(hosts.remove(0))
}

/// The renderer sources of the directory `dir` (its `.rs` files), by name.
pub fn sources(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut all: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "rs")).collect();
    all.sort();
    Ok(all)
}

/// The host of every renderer source of the directory `dir` ([`sources`]), in one build: they
/// share one program, which serves the one it is started for ([`Host::renderer`]), so another
/// source costs its own compiling alone. Every diagnostic where one does not build, by its file.
pub fn build_all(dir: &Path) -> Result<Vec<Host>, Vec<Diagnostic>> {
    let dir = dir.canonicalize().map_err(|e| said(format!("{}: {e}", dir.display())))?;
    let all = sources(&dir).map_err(said)?;
    if all.is_empty() { Ok(vec![]) } else { built(&dir, &all, Made::Host) }
}

/// The hosts of `sources`, one program made for `of` (the one source, or the directory of them); or
/// the box of the one source, its file standing as the program (`made`).
fn built(of: &Path, sources: &[PathBuf], made: Made) -> Result<Vec<Host>, Vec<Diagnostic>> {
    let (root, target, profile) = workspace();
    let features = crate::code().features;
    let lead = if made == Made::Box { "box" } else { "host" };
    let name = format!("{lead}-{}-{:016x}", word(&stem(of)), hash(&format!("{} {features:?}", of.display())));
    let dir = target.join("hosts").join(&name);
    fs::create_dir_all(&dir).map_err(|e| said(format!("{}: {e}", dir.display())))?;
    let manifest = fs::read_to_string(root.join("Cargo.toml")).map_err(|e| said(format!("the workspace's manifest: {e}")))?;
    let at = |p: &str| root.join(p).display().to_string();
    // Its library has the package's name as an identifier.
    let (library, name) = match made {
        Made::Host => (String::new(), name),
        Made::Box => {
            let target = name.replace('-', "_");
            (format!("[lib]\nname = {target:?}\ncrate-type = [\"cdylib\"]\n\n"), target)
        }
    };
    let manifest = format!(
        "[package]\nname = {name:?}\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\nbuild = {:?}\n\n{library}\
         [dependencies]\nmr-core = {{ path = {:?} }}\nmr-parts = {{ path = {:?}, features = {features:?} }}\n\n\
         # Its build script reads the JSON of the nodes laid out beside a source.\n\
         [build-dependencies]\nserde_json = \"1\"\n\n\
         # Its own workspace, not the one around it.\n[workspace]\n{}",
        dir.join("build.rs").display().to_string(),
        at("crates/mr-core"),
        at("crates/mr-parts"),
        taken_tables(&manifest, &root),
    );
    let (mut modules, mut served) = (String::new(), String::new());
    for (k, source) in sources.iter().enumerate() {
        modules.push_str(&format!("#[path = {:?}]\nmod renderer{k};\n", source.display().to_string()));
        let main = format!("mr_parts::host::main::<renderer{k}::{RENDERER}>(own({k}))");
        served.push_str(&format!("        ({:?}, || {main}),\n", stem(source)));
    }
    let main = format!(
        "//! The host of {}, made by mr_parts::host: it serves the struct `{RENDERER}` of the renderer\n\
         //! it is started for.\n{modules}\n\
         include!(concat!(env!(\"OUT_DIR\"), \"/own.rs\"));\n\n\
         fn main() -> Result<(), String> {{\n    mr_parts::host::main_of(&[\n{served}    ])\n}}\n",
        of.display(),
    );
    let boxed = format!(
        "//! The box of {}, made by mr_parts::host.\n{modules}\n\
         include!(concat!(env!(\"OUT_DIR\"), \"/own.rs\"));\n\n\
         struct Of;\n\nimpl mr_parts::boxed::Source for Of {{\n    \
         fn builder() -> mr_parts::boxed::Builder {{\n        \
         mr_parts::boxed::Builder::new(|settings| mr_parts::host::made::<renderer0::{RENDERER}>(&own(0), settings))\n    }}\n}}\n\n\
         #[unsafe(no_mangle)]\n#[allow(non_upper_case_globals)]\n\
         pub static {}: mr_parts::boxed::Interface = mr_parts::boxed::interface::<Of>();\n",
        of.display(),
        mr_box::SYMBOL,
    );
    let (root_file, text) = if made == Made::Box { ("src/lib.rs", boxed) } else { ("src/main.rs", main) };
    let lock = dir.join("Cargo.lock");
    let script = build_script(&root, of, sources);
    let written = [(dir.join("Cargo.toml"), manifest), (dir.join(root_file), text), (dir.join("build.rs"), script)];
    fs::create_dir_all(dir.join("src")).map_err(|e| said(format!("{}: {e}", dir.display())))?;
    for (path, text) in &written {
        write_changed(path, text).map_err(said)?;
    }
    // The versions the workspace builds with, so the host resolves no others.
    if !lock.exists() {
        fs::copy(root.join("Cargo.lock"), &lock).map_err(|e| said(format!("{}: {e}", lock.display())))?;
    }
    let into = target.join("hosts").join(hosts_target(&features));
    let (program, warnings) = cargo_built(&dir, &name, &profile, &into)?;
    let runs = if cfg!(windows) { own_copy(&program).map_err(said)? } else { program.clone() };
    let hosts = target.join("hosts");
    let mut read = dep_info(&program.with_extension("d"));
    read.retain(|f| !f.starts_with(&hosts));
    let host = |source: &PathBuf| Host {
        source: source.clone(),
        program: runs.clone(),
        warnings: warnings.clone(),
        sources: read.clone(),
    };
    Ok(sources.iter().map(host).collect())
}

/// The program (or shared library) cargo builds of the package `name` in `dir`, in `profile` into
/// `target`, and what the compiler warned of it; where it fails, what the compiler said of the
/// package, and the errors of every other crate built for it.
fn cargo_built(
    dir: &Path,
    name: &str,
    profile: &str,
    target: &Path,
) -> Result<(PathBuf, Vec<Diagnostic>), Vec<Diagnostic>> {
    let cargo = std::env::var_os("CARGO").unwrap_or("cargo".into());
    let mut child = Command::new(&cargo)
        .args(["build", "--message-format=json", "--profile", profile, "--manifest-path"])
        .arg(dir.join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", target)
        .current_dir(dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| said(crate::libraries::unstarted(Path::new(&cargo), &e)))?;
    let mut stderr = child.stderr.take().expect("piped");
    let cargo_said = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let (mut diagnostics, mut program) = (vec![], None);
    for message in Message::parse_stream(BufReader::new(child.stdout.take().expect("piped"))).flatten() {
        match message {
            Message::CompilerMessage(m) => diagnostics.extend(diagnostic(m, dir, name)),
            Message::CompilerArtifact(a) if a.target.name == name => {
                let library = a.filenames.into_iter().find(|f| f.extension() == Some(DLL_EXTENSION));
                program = a.executable.or(library).map(PathBuf::from);
            }
            _ => {}
        }
    }
    let ended = child.wait().map_err(|e| said(format!("cargo: {e}")))?;
    let cargo_said = cargo_said.join().unwrap_or_default();
    match program {
        Some(program) if ended.success() => Ok((program, diagnostics)),
        _ if diagnostics.iter().any(|d| d.error) => Err(diagnostics),
        _ => {
            // From the first error on: what a build script said stands in the lines after it.
            let lines = || cargo_said.lines().map(str::trim).filter(|l| !l.is_empty());
            let first = lines().position(|l| l.starts_with("error")).unwrap_or(0);
            let why = lines().skip(first).collect::<Vec<_>>().join("; ");
            Err(said(format!("the build failed ({ended}): {why}")))
        }
    }
}

/// What the compiler said in `m`, built for the package `name` in `dir`: an error of any crate,
/// one of another than the package by that crate's name; a warning of the package alone. One of no
/// place (the linker's) says its notes too, where its cause stands.
fn diagnostic(m: CompilerMessage, dir: &Path, name: &str) -> Option<Diagnostic> {
    let (own, said) = (m.target.name == name, m.message);
    let error = match said.level {
        DiagnosticLevel::Error | DiagnosticLevel::Ice => true,
        DiagnosticLevel::Warning if own => false,
        _ => return None,
    };
    let span = said.spans.iter().find(|s| s.is_primary);
    let of = if own { String::new() } else { format!("the crate `{}`: ", m.target.name) };
    let mut message = of + &said.message;
    if span.is_none() {
        said.children.iter().for_each(|c| message.push_str(&format!("\n{}", c.message)));
    }
    // A crate's files are named from the directory its compiler ran in, one its root file lies in.
    let file = |named: &str| {
        let mut within = m.target.src_path.as_std_path().ancestors().map(|d| d.join(named));
        within.find(|f| f.is_file()).unwrap_or_else(|| dir.join(named))
    };
    Some(Diagnostic {
        error,
        file: span.map(|s| file(&s.file_name)),
        line: span.map_or(0, |s| s.line_start),
        column: span.map_or(0, |s| s.column_start),
        message,
    })
}

/// How long a copy ([`own_copy`]) no build gives any more is left for who may still start it.
const COPY_KEPT: Duration = Duration::from_secs(24 * 3600);

/// The directory, in the one programs are built into, of the copies they run from ([`own_copy`]).
const COPIES: &str = "run";

/// A copy of the program `built`, to be run in its place, with one of the shared libraries beside
/// it: Windows lets no file a process runs be written, so while a host ran, the next build of its
/// edited source, or of a library changed, would fail. Copies are named by what they hold, the
/// libraries' by a directory for all programs built with the same, so that builds made against
/// those are found again; it lies within the build's own, where the crates they were built with
/// are found. Removes the copies of other builds once old, those a process runs apart.
fn own_copy(built: &Path) -> Result<PathBuf, String> {
    let at = |e: std::io::Error| format!("{}: {e}", built.display());
    let beside = built.parent().expect("a file");
    let mut libraries = vec![];
    for entry in fs::read_dir(beside).map_err(at)?.flatten() {
        if entry.path().extension().is_some_and(|x| x == DLL_EXTENSION) {
            libraries.extend(made_of(&entry.path()));
        }
    }
    libraries.sort();
    let mut held = vec![];
    for file in &libraries {
        held.push((file.file_name().expect("a file"), fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?));
    }
    let named: String = held.iter().map(|(name, bytes)| format!("{name:?} {:016x} ", hash_of(bytes))).collect();
    let copies = beside.join(COPIES);
    let dir = copies.join(format!("{:016x}", hash(&named)));
    fs::create_dir_all(&dir).map_err(at)?;
    for (name, bytes) in &held {
        put(bytes, &dir.join(name))?;
    }
    let program = fs::read(built).map_err(at)?;
    let ending = built.extension().unwrap_or_default().to_string_lossy();
    let copy = dir.join(format!("{}.{:016x}.{ending}", stem(built), hash_of(&program)));
    put(&program, &copy)?;

    let old = |e: &fs::DirEntry| {
        e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e > COPY_KEPT))
    };
    let (before, after) = (format!("{}.", stem(built)), format!(".{ending}"));
    for other in fs::read_dir(&dir).map_err(at)?.flatten() {
        let file = other.file_name().to_string_lossy().into_owned();
        let digest = file.strip_prefix(&before).and_then(|f| f.strip_suffix(&after));
        if digest.is_some_and(|d| d.len() == 16) && other.path() != copy && old(&other) {
            let _ = fs::remove_file(other.path());
        }
    }
    for other in fs::read_dir(&copies).map_err(at)?.flatten() {
        if other.path() != dir && old(&other) && !in_use(&other.path()) {
            let _ = fs::remove_dir_all(other.path());
        }
    }
    Ok(copy)
}

/// Whether a file of the directory `dir` may not be written, as Windows says of one a process runs.
/// Asked of all before any is removed, so that who runs one keeps the others.
fn in_use(dir: &Path) -> bool {
    let free = |f: &Path| f.is_dir() || fs::File::options().write(true).open(f).is_ok();
    fs::read_dir(dir).map_or(true, |mut all| !all.all(|e| e.is_ok_and(|e| free(&e.path()))))
}

/// Puts `bytes` at `path`, a file named by what it holds, unless it is there.
fn put(bytes: &[u8], path: &Path) -> Result<(), String> {
    if path.is_file() {
        return Ok(());
    }
    let part = on_disk::beside(path);
    fs::write(&part, bytes).map_err(|e| format!("{}: {e}", part.display()))?;
    on_disk::place(&part, path).or_else(|why| {
        let _ = fs::remove_file(&part);
        // Another process may have put the same there and run it.
        if path.is_file() { Ok(()) } else { Err(why) }
    })
}

/// The target directory, under `<target>/hosts`, of hosts building the library with `features`:
/// one per set, as a dependency's dylib is named alike whatever its features.
fn hosts_target(features: &[String]) -> String {
    if features.is_empty() { "target".into() } else { format!("target-{}", features.join("+")) }
}

/// The argument giving a compile option, as `--option=NAME=VALUE`.
const OPTION: &str = "--option=";

/// The arguments giving each option of `options` that is not at its default, as a worker's
/// command line takes them ([`options_given`]; the workspace's program takes the same).
pub fn option_args(options: &Options) -> Vec<String> {
    options.changed().map(|(name, value)| format!("{OPTION}{name}={value}")).collect()
}

/// The options this process's command line gives ([`option_args`]), the rest defaults.
pub fn options_given() -> Result<Options, String> {
    std::env::args().filter_map(|a| a.strip_prefix(OPTION).map(str::to_string)).try_fold(Options::default(), |o, a| o.with_word(&a))
}

/// The command running the program of `host`, compiling with `options`.
pub fn command(host: &Host, options: &Options) -> Command {
    let mut command = host.started();
    command.args(option_args(options)).stdout(Stdio::null());
    command
}

/// The host `host` ([`build`]) run in a worker process, compiling with `options`.
pub fn start(host: &Host, options: &Options) -> Worker {
    start_with(host, options, &Settings::default())
}

/// [`start`], its pipeline given `settings` ([`serve`]).
pub fn start_with(host: &Host, options: &Options, settings: &Settings) -> Worker {
    let mut command = command(host, options);
    command.args(settings.words());
    Worker::start(&host.renderer(), command, "")
}

/// The library a pipeline the worker reported ([`Reported`]) is shown and fed by in another
/// process: this crate's, what the program defines added as declared ([`Reported::added`]).
pub fn library(reported: &Reported) -> Library {
    reported.added(crate::library())
}

/// Each diagnostic a line.
fn lines(d: Vec<Diagnostic>) -> String {
    d.iter().map(|d| d.to_string()).collect::<Vec<_>>().join("\n")
}

/// The pipeline the renderer source `source` builds, with the places of its calls, as the
/// worker process of its host reports it; why there is none in words, each diagnostic a line.
pub fn pipeline(source: &Path) -> Result<BuiltPipeline, String> {
    reported(source).map(|r| r.pipeline)
}

/// [`pipeline`] with the nodes the source defines, as the worker reports them.
pub fn reported(source: &Path) -> Result<Reported, String> {
    let worker = start(&build(source).map_err(lines)?, &Options::default());
    worker.pipeline().wait().map_err(|f| f.to_string())?
}

/// What `R` builds given `settings` ([`crate::assembled_with`]), the nodes it defines running
/// `own`.
pub fn made<R: Build>(own: &Own, settings: &Settings) -> Result<Assembled, String> {
    let mut made = crate::assembled_with(pipeline::build::<R>, settings)?;
    own.put(&mut made);
    Ok(made)
}

/// Serves the renderer `R` as a worker ([`worker::serve_built`]): its pipeline, as an instance
/// of it builds it, given the settings its command line gives ([`crate::assembled_with`]), compiled with
/// this library and the nodes it defines (running `own`), and the options its command
/// line gives ([`options_given`]).
pub fn serve<R: Build>(own: Own) -> Result<(), String> {
    let (options, settings) = (options_given()?, Settings::given()?);
    let compile = move |a: &Assembled| CompiledPipeline::compile_with(&a.pipeline, &a.library, options);
    worker::serve_built(settings, move |settings| made::<R>(&own, settings), compile)
}

/// The argument asking a host's program to serve as a far machine ([`main`]).
pub const FAR: &str = "far";

/// The environment variable holding the key a host's program serving as a far machine takes.
pub const FAR_KEY: &str = "MR_FAR_KEY";

/// Serves the renderer `R` as a far machine ([`mr_core::far::serve`]), as [`serve`] serves it as
/// a worker: on the address its argument after [`FAR`] gives, else 127.0.0.1 and a port the
/// system takes, taking callers showing the key [`FAR_KEY`] holds.
fn far<R: Build>(own: Own) -> Result<(), String> {
    let (options, settings) = (options_given()?, Settings::given()?);
    let key = mr_core::far::Key::from_env(FAR_KEY)?;
    let address = std::env::args().nth(2).filter(|a| !a.starts_with("--") && !a.contains('='));
    let address = address.map(|a| a.parse().map_err(|e| format!("`{a}` is no address: {e}"))).transpose()?;
    let compile = move |a: &Assembled| CompiledPipeline::compile_with(&a.pipeline, &a.library, options);
    mr_core::far::serve(address, key, move || made::<R>(&own, &settings), compile)
}

/// The command running the program of `host` as a far machine ([`FAR`]), compiling with
/// `options`: the caller sets [`FAR_KEY`] on it; it says where it listens on its standard
/// output, piped.
pub fn far_side(host: &Host, options: &Options) -> Command {
    let mut command = host.started();
    command.arg(FAR).args(option_args(options)).stdout(Stdio::piped());
    command
}

/// The argument asking a host's program for the checks of what its renderer defines
/// ([`main`]).
pub const CHECK: &str = "check";

/// What a check of what a program defines says ([`checks`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Checked {
    /// What each check gave: a score, or a check not made and why.
    pub lines: Vec<String>,
    /// Each failure, in words.
    pub failures: Vec<String>,
}

/// The line of a host's program saying a failure ([`main`]).
const FAILED: &str = "failed: ";

/// The checks of what `a`'s program defines. Its nodes, each as a node of the library is
/// checked: the library takes it ([`meta::refusal`]), every feature it declares can be on
/// ([`scoring::never_on`]), what is warned of its knobs is said ([`unstated`]), it declares the
/// state it reads ([`scoring::state_reads`]), it answers alike given back what it kept on disk
/// ([`scoring::given_back`]), and, where it names its reference, or some judge the source it is,
/// its check against that one at every placement its code offers ([`scoring::check`], over
/// `sampling`), each score judged by the loss the node states alone ([`guard::beyond_loss`]:
/// one not reachable on this machine is no failure). One no reference judges meets the first four.
/// Each way it gives a node of its own is held to what it says it loses, as a type's is
/// ([`scoring::own_way_round_trips`]), and so is each way of an edge type that only its own
/// nodes state ([`scoring::own_type_round_trips`]). The library's own nodes are not
/// checked again, nor scores held against the records (the library's).
pub fn checks(a: &Assembled, sampling: &Sampling) -> Checked {
    let (lib, mut out) = (&a.library, Checked::default());
    for name in &a.own {
        let c = lib.node(name).expect("assembled with the library");
        if let Some(why) = meta::refusal(lib, name, &c).or_else(|| scoring::never_on(name, &c).err()) {
            out.failures.push(why);
            continue;
        }
        out.lines.extend(unstated(&format!("node `{name}`"), &c.knobs).into_iter().map(|w| format!("warning: {w}")));
        match scoring::state_reads(lib, &c) {
            Err(why) => {
                out.failures.push(format!("{name}: reads its state without declaring it: {why}"));
                continue;
            }
            Ok(StateReads::NotCovered(why)) => out.lines.push(format!("{name}: state reads not covered: {why}")),
            Ok(_) => {}
        }
        if let Err(why) = scoring::given_back(lib, name, &c) {
            out.failures.push(why);
            continue;
        }
        if !scoring::has_reference(lib, &c) {
            out.lines.push(format!("{name}: no reference judges it: checked by its declaration alone"));
            continue;
        }
        for s in scoring::check(lib, name, sampling) {
            match guard::beyond_loss(lib, &s) {
                Some(why) => out.failures.push(format!("{s}: {why}")),
                None => out.lines.push(s.to_string()),
            }
        }
    }
    for (ty, way, tried) in scoring::own_type_round_trips(lib, &a.own) {
        match tried {
            Ok(n) => out.lines.push(format!("`{ty}`: way `{way}` gives back every value of {n} tried")),
            Err(why) => out.failures.push(format!("`{ty}`: way `{way}`: {why}")),
        }
    }
    for (name, tried) in scoring::own_way_round_trips(&a.pipeline, lib) {
        match tried {
            Ok((ty, of)) => out.lines.push(format!("`{name}`: gives back every value of `{ty}` tried, of {of} ways of providing one")),
            Err(why) => out.failures.push(format!("`{name}`: {why}")),
        }
    }
    out
}

/// What a host's program runs, the nodes `R` defines running `own` (as its build derived
/// it): asked [`CHECK`] (its first argument), the checks of what `R` defines
/// ([`checks`], at the default sampling), each line said on its own (a failure's led by
/// `failed: `), an error where one fails; asked [`FAR`], it serves `R` as a far machine; else it
/// serves `R` as a worker ([`serve`]).
pub fn main<R: Build>(own: Own) -> Result<(), String> {
    match std::env::args().nth(1).as_deref() {
        Some(CHECK) => {}
        Some(FAR) => return far::<R>(own),
        _ => return serve::<R>(own),
    }
    let checked = checks(&made::<R>(&own, &Settings::default())?, &Sampling::default());
    checked.lines.iter().for_each(|l| println!("{}", l.replace('\n', " ")));
    checked.failures.iter().for_each(|f| println!("{FAILED}{}", f.replace('\n', " ")));
    match checked.failures.len() {
        0 => Ok(()),
        n => Err(format!("{n} checks of what it defines failed")),
    }
}

/// What a host's program runs for one of its renderers ([`main`] of it).
pub type Main = fn() -> Result<(), String>;

/// What a host's program of the renderers `all` (each by name, [`Host::renderer`]) runs:
/// [`main`] of the one it is started for ([`command`]).
pub fn main_of(all: &[(&str, Main)]) -> Result<(), String> {
    let named = std::env::var(SERVED).ok();
    let one = match (&named, all) {
        (None, [one]) => Some(one),
        _ => all.iter().find(|(name, _)| named.as_deref() == Some(*name)),
    };
    let names = || all.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ");
    one.ok_or_else(|| format!("{SERVED} names none of its renderers ({})", names()))?.1()
}

/// The checks of what the renderer source `source` defines ([`checks`]), as the
/// program of its host, built ([`build`]), makes them when asked [`CHECK`]; the build's
/// diagnostics where it fails. A program that ends otherwise than its checks say is a failure.
pub fn check(source: &Path) -> Result<Checked, Vec<Diagnostic>> {
    let host = build(source)?;
    let ran = host.started().arg(CHECK).output().map_err(|e| said(format!("{}: {e}", host.program.display())))?;
    let mut checked = Checked::default();
    for line in String::from_utf8_lossy(&ran.stdout).lines() {
        match line.strip_prefix(FAILED) {
            Some(f) => checked.failures.push(f.into()),
            None => checked.lines.push(line.into()),
        }
    }
    if ran.status.success() != checked.failures.is_empty() {
        let stderr = String::from_utf8_lossy(&ran.stderr);
        checked.failures.push(format!("its checks ended so ({}): {}", ran.status, stderr.trim()));
    }
    Ok(checked)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A patch's path stands in a host's manifest as text of TOML, where a backslash (a path of
    /// Windows has one before every name) begins an escape.
    #[test]
    fn a_patch_is_taken_from_a_root_with_backslashes() {
        let manifest = "[package]\nname = \"x\"\n[patch.crates-io]\nnaga = { path = \"vendor/naga\", package = \"naga\" }\n";
        let root = Path::new(r"C:\mr\bench");
        let taken = taken_tables(manifest, root);
        let naga = root.join("vendor/naga").display().to_string().replace('\\', r"\\");
        assert_eq!(taken.trim(), format!("[patch.crates-io]\nnaga = {{ path = \"{naga}\", package = \"naga\" }}"));
    }

    /// A name's spaces are read as its own, and so are the backslashes of a path of Windows.
    #[test]
    fn dep_info_lists_paths_with_spaces_and_backslashes() {
        let named = |t: &str| listed(t).iter().map(|p| p.display().to_string()).collect::<Vec<_>>();
        assert_eq!(named("/t/host: /a/b.rs /my\\ own/c\\ d.rs\n\n/a/b.rs:\n"), ["/a/b.rs", "/my own/c d.rs"]);
        assert_eq!(named(r"C:\t\host.exe: C:\mr\build.rs \\?\C:\my\ own\c.rs"), [r"C:\mr\build.rs", r"\\?\C:\my own\c.rs"]);
        assert!(named("").is_empty() && named("/t/host: ").is_empty());
    }

    /// Of a package whose dependency does not build, the refusal is the compiler's own error of that
    /// dependency: by its name, at its place, or with what the linker said, which has none.
    #[test]
    fn a_dependency_that_does_not_build_says_the_compiler_s_error() {
        let dir = mr_seeded::Scratch::new("host-dependency");
        let write = |file: &str, text: &str| {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let package = |name: &str, rest: &str| {
            format!("[package]\nname = {name:?}\nversion = \"0.0.0\"\nedition = \"2024\"\n{rest}")
        };
        let needs = "[dependencies]\nother = { path = \"../other\" }\n[workspace]\n";
        write("one/Cargo.toml", &package("one", needs));
        write("one/src/main.rs", "fn main() {}\n");
        write("other/Cargo.toml", &package("other", "[lib]\ncrate-type = [\"dylib\"]\n"));
        let refused = |text: &str| {
            write("other/src/lib.rs", text);
            cargo_built(&dir.join("one"), "one", "dev", &dir.join("built")).expect_err("it does not build")
        };
        let typed = refused("pub fn wrong() -> u32 {\n    \"a text\"\n}\n");
        let d = typed.iter().find(|d| d.file.is_some()).unwrap_or_else(|| panic!("{typed:?}"));
        let at = (d.file.clone(), d.line, d.column);
        assert_eq!(at, (Some(dir.join("other/src/lib.rs")), 2, 5), "{d}");
        let says = |d: &Diagnostic, all: [&str; 2]| d.error && all.iter().all(|w| d.message.contains(w));
        assert!(says(d, ["`other`", "mismatched types"]), "{d}");
        let linked = refused(
            "#[link(name = \"mr_not_there\")]\nunsafe extern \"C\" {\n    fn mr_absent();\n}\n\n\
             pub fn f() {\n    unsafe { mr_absent() }\n}\n",
        );
        assert!(linked.iter().any(|d| says(d, ["`other`: linking with", "mr_not_there"])), "{linked:?}");
        fs::remove_dir_all(dir).unwrap();
    }

    /// A build has a copy of its own to run, one while it is the same, beside it copies of the
    /// libraries it was built with, which stand while others are built; one no build gives any more
    /// is removed once it is old, no other file with it.
    #[test]
    fn each_build_of_a_host_runs_from_a_copy_of_its_own() {
        let dir = mr_seeded::Scratch::new("host-copies");
        let (built, library) = (dir.join("host-a.exe"), dir.join(format!("parts.{DLL_EXTENSION}")));
        let build = |holds: &str, with: &str| {
            fs::write(&built, holds).unwrap();
            fs::write(&library, with).unwrap();
            own_copy(&built).unwrap()
        };
        let with = |copy: &Path| copy.with_file_name(library.file_name().unwrap());
        let runs = |copy: &PathBuf| [copy.clone(), with(copy)].map(|p| fs::read_to_string(p).unwrap());
        let (first, again, second) = (build("one", "with"), build("one", "with"), build("two", "with"));
        assert_eq!(first, again);
        assert!(first != second && first.parent() == second.parent());
        let changed = build("two", "changed");
        assert!(changed.parent() != second.parent() && changed.ancestors().any(|d| d == &*dir));
        assert_eq!([&first, &second, &changed].map(runs), [["one", "with"], ["two", "with"], ["two", "changed"]]);

        let old = |path: &Path| {
            let then = std::time::SystemTime::now() - 2 * COPY_KEPT;
            dated(path).set_modified(then).unwrap();
        };
        let others = ["host-a.pdb", "host-a-b.exe", "host-a-b.0123456789abcdef.exe"].map(|n| first.with_file_name(n));
        others.iter().for_each(|p| fs::write(p, "").unwrap());
        others.iter().chain([&first, &second]).for_each(|p| old(p));
        assert_eq!(build("two", "with"), second);
        assert!(!first.exists() && second.is_file() && others.iter().all(|p| p.is_file()) && changed.is_file());
        old(second.parent().unwrap());
        old(changed.parent().unwrap());
        #[cfg(windows)]
        {
            // Its library held as one a process runs is: none may write or remove it.
            use std::os::windows::fs::OpenOptionsExt;
            let held = fs::File::options().read(true).share_mode(1).open(with(&changed)).unwrap();
            build("two", "with");
            assert_eq!(runs(&changed), ["two", "changed"]);
            drop(held);
        }
        assert_eq!(build("two", "with"), second);
        assert_eq!(runs(&second), ["two", "with"]);
        let left = fs::read_dir(dir.join(COPIES)).unwrap().flatten().map(|e| e.path()).collect::<Vec<_>>();
        assert_eq!(left, [second.parent().unwrap()]);
        fs::remove_dir_all(dir).unwrap();
    }

    /// The file or directory at `path`, open for its date to be set.
    fn dated(path: &Path) -> fs::File {
        let mut options = fs::File::options();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // The right to write attributes, and the flag a directory is opened with.
            options.access_mode(0x100).custom_flags(0x0200_0000);
        }
        options.read(true).open(path).unwrap()
    }
}
