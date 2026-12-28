//! A compiled pipeline as a box ([`mr_box`]): the inside of the five functions a program running it
//! calls. The pipeline is compiled as the box opens, by this library; its ports are those the
//! pipeline states, each of its type's stored form: its inputs, the knobs of its node instances
//! (`INSTANCE.KNOB`) and its outputs.
//!
//! One run gives every output its value: a value nobody took is gone with the next run, and an
//! output no one ever took is left where it was made, on its device. What a box takes on a device
//! has its handle as this library's back end holds it ([`mr_core::Buf`]).
//!
//! The files its nodes read ([`mr_core::Node::files`]) are lent by whoever opens it ([`Host`]).
//!
//! [`crate::host::build_box`] makes the file of a pipeline's source; [`around`] opens one around a
//! pipeline this process compiled.
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    ptr,
    sync::{Arc, Mutex},
};

pub use mr_box::Interface;
use mr_box::{Bytes as _, DEVICE, DONE, FAILED, HOST, Host, KEY, Knob, NO_PORT, NOTHING, Open, Port, Running, Side, Text, Value, WRONG_TYPE, WRONG_VALUE};
pub use mr_core::pipeline::Builder;
use mr_core::{
    BuiltPipeline, CompiledPipeline, InputElement, Library, Options,
    compile::{Format, Output},
    pipeline::{Assembled, End, Settings, chain::Chain},
};

/// What builds the pipeline of a box.
pub trait Source {
    fn builder() -> Builder;
}

/// What the box of `S` holds: its pipeline as built where nothing is chosen, the chain of post
/// effects holding no effect, so the step alone that closes it. Why that step is refused, where it
/// is, is a finding: a box has no way to say one yet ([`mr_box`]).
fn assembled<S: Source>() -> Result<Assembled, String> {
    S::builder().build(&Settings::default(), Some(&Chain::default()))
}

/// What the box of `S` exports.
pub const fn interface<S: Source>() -> Interface {
    Interface { key: KEY, listing: listing::<S>, open: open::<S>, put, take, close }
}

/// The type of a pipeline's end: that of an input, a group, or a node's output.
fn type_of(pipeline: &BuiltPipeline, lib: &Library, end: &End) -> Option<String> {
    let input = pipeline.inputs.iter().find(|i| i.name == end.instance).map(|i| i.ty.clone());
    let group = || pipeline.groups.iter().find(|g| g.name == end.instance).map(|g| g.ty.clone());
    let output = || {
        let node = lib.node(&pipeline.instances.iter().find(|n| n.id == end.instance)?.node)?;
        node.outputs.iter().find(|p| p.name == end.port).map(|p| p.category_name())
    };
    input.or_else(group).or_else(output)
}

/// The ports of the box of `pipeline`, of `lib`, by number: its inputs as it is compiled (one of a
/// type of members as its members), the knobs of its node instances, its outputs.
pub fn ports(pipeline: &BuiltPipeline, lib: &Library) -> Result<Vec<Port>, String> {
    let port = |side, name: &str, ty: &str, parts, words| Port { side, name: name.into(), ty: ty.into(), parts, words, knob: None };
    let traced = mr_core::members::as_compiled(pipeline, lib).map_err(|e| said(&e))?;
    let mut all = vec![];
    for input in &traced.pipeline.inputs {
        let (element, held) = traced.input_held(&input.name)?;
        let words = held.stored.ok_or(format!("input `{}` has no stored form", input.name))?.words;
        all.push(port(Side::In, &input.name, &element.ty, element.parts, words));
    }
    for instance in &pipeline.instances {
        for k in lib.node(&instance.node).map_or(vec![], |n| n.knobs) {
            let set = instance.knobs.iter().rev().find(|s| s.0 == k.name).map(|s| s.1);
            let (least, most) = k.range.unwrap_or((f64::NEG_INFINITY, f64::INFINITY));
            let knob = Knob { value: set.unwrap_or(k.default_value()), range: [least, most] };
            let named = port(Side::Knob, &format!("{}.{}", instance.id, k.name), Port::NUMBER, vec![], 2);
            all.push(Port { knob: Some(knob), ..named });
        }
    }
    for (name, end) in &pipeline.outputs {
        let ty = type_of(pipeline, lib, end).ok_or(format!("output `{name}` shows nothing"))?;
        let held = mr_core::input::stored_type(lib, &ty)?;
        // An output holds every part its type states.
        let every: Vec<String> = held.parts.as_ref().map_or(vec![], |p| p.parts.iter().map(|p| p.name.to_string()).collect());
        let held = held.holding_parts(&every).ok_or(format!("output `{name}`: `{ty}` holds no value of all its parts"))?;
        let words = held.stored.ok_or(format!("output `{name}` has no stored form"))?.words;
        all.push(port(Side::Out, name, &ty, every, words));
    }
    Ok(all)
}

/// `reasons`, one text.
fn said(reasons: &[mr_core::Invalid]) -> String {
    reasons.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("; ")
}

/// A box open.
struct Boxed {
    ports: Vec<(Port, u64)>,
    /// What one call at a time has; poisoned by a crash, and then the box has failed.
    inside: Mutex<Inside>,
}

struct Inside {
    compiled: CompiledPipeline,
    /// Per port, what the last run made of it and nobody took; of an output alone.
    made: Vec<Option<Output>>,
    /// Per port, the form its value was last asked for in, once it was.
    asked: Vec<Option<u32>>,
    runs: u64,
}

impl Boxed {
    fn new(mut compiled: CompiledPipeline, ports: Vec<Port>) -> Result<Boxed, String> {
        let asked = vec![None; ports.len()];
        let made = ports.iter().map(|_| None).collect();
        formed(&mut compiled, &ports_of(&ports), &asked)?;
        let ports = ports.into_iter().map(|p| (p.of(), p)).map(|(of, p)| (p, of)).collect();
        Ok(Boxed { ports, inside: Mutex::new(Inside { compiled, made, asked, runs: 0 }) })
    }

    /// Port `port`, where it is on a side `side` takes, with the number of its type.
    fn port(&self, port: u32, side: impl Fn(Side) -> bool) -> Result<(usize, &Port, u64), u32> {
        let (p, of) = self.ports.get(port as usize).filter(|p| side(p.0.side)).ok_or(NO_PORT)?;
        Ok((port as usize, p, *of))
    }

    fn put(&self, port: u32, value: &Value) -> Result<(), u32> {
        let (_, port, of) = self.port(port, |s| s != Side::Out)?;
        let words = value.as_words().filter(|_| value.of() == of).ok_or(WRONG_TYPE)?;
        let mut inside = self.inside.lock().map_err(|_| FAILED)?;
        let p = &mut inside.compiled;
        let set = match port.side {
            Side::Knob => {
                let bytes = value.bytes().and_then(|b| b.try_into().ok()).ok_or(WRONG_VALUE)?;
                let (instance, knob) = port.name.rsplit_once('.').expect("named so");
                p.set_knob(instance, knob, f64::from_ne_bytes(bytes))
            }
            _ => p.set_input(&port.name, &InputElement { ty: port.ty.clone(), parts: port.parts.clone() }, words.to_vec()),
        };
        match (p.failure(), set) {
            (Some(_), _) => Err(FAILED),
            (None, Err(_)) => Err(WRONG_VALUE),
            (None, Ok(())) => Ok(()),
        }
    }

    fn take(&self, port: u32, form: u32, wait: bool) -> Result<Value, u32> {
        let (k, port, of) = self.port(port, |s| s == Side::Out)?;
        if form != HOST && form != DEVICE {
            return Err(WRONG_TYPE);
        }
        let mut inside = self.inside.lock().map_err(|_| FAILED)?;
        let Inside { compiled, made, asked, runs } = &mut *inside;
        if compiled.failure().is_some() {
            return Err(FAILED);
        }
        if asked[k] != Some(form) {
            asked[k] = Some(form);
            formed(compiled, &ports_of(self.ports.iter().map(|p| &p.0)), asked).map_err(|_| FAILED)?;
        }
        if made[k].is_none() && wait {
            // What nobody took is let go of first: its memory is the next run's.
            made.iter_mut().for_each(|m| *m = None);
            let given = compiled.next_values().map_err(|_| FAILED)?;
            *runs += 1;
            for value in given {
                let at = self.ports.iter().position(|p| p.0.side == Side::Out && p.0.name == value.name);
                made[at.expect("every output is a port")] = Some(value);
            }
        }
        let value = made[k].take().ok_or(NOTHING)?;
        debug_assert_eq!((&value.ty, &value.parts), (&port.ty, &port.parts), "listed as it is");
        let extent = value.extent.unwrap_or_default();
        let handed = match value.lives {
            Some(lives) if form == HOST => Value::words(compiled.read_lives(&lives).map_err(|_| FAILED)?, of),
            Some(lives) => Value::on_device(lives.buffer, of, 4 * lives.words),
            None => Value::words(value.words, of),
        };
        Ok(handed.made(*runs, extent))
    }
}

/// The names of the outputs among `ports`, by number; `None`: another port.
fn ports_of<'a>(ports: impl IntoIterator<Item = &'a Port>) -> Vec<Option<&'a str>> {
    ports.into_iter().map(|p| (p.side == Side::Out).then_some(p.name.as_str())).collect()
}

/// `compiled` gives each of `outputs` in the form it was last `asked` for from its next run on; one
/// never asked for where it lives, so that it is not read back.
fn formed(compiled: &mut CompiledPipeline, outputs: &[Option<&str>], asked: &[Option<u32>]) -> Result<(), String> {
    let form = |a: &Option<u32>| if *a == Some(HOST) { Format::Words } else { Format::Here };
    let formats: Vec<_> = outputs.iter().zip(asked).filter_map(|(name, a)| Some(((*name)?, form(a)))).collect();
    compiled.give_as(&formats)
}

/// What `work` gives; a crash in it, in words.
fn contained<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|crash| {
        let text = crash.downcast_ref::<String>().cloned().or_else(|| crash.downcast_ref::<&str>().map(|s| s.to_string()));
        // Dropping it may crash again.
        std::mem::forget(crash);
        Err(format!("crashed: {}", text.unwrap_or_default()))
    })
}

/// The answer of `work` on the open box `open`; a crash in it fails the box.
///
/// # Safety
/// `open` is a box these functions opened, not closed yet.
unsafe fn answer(open: *mut Open, work: impl FnOnce(&Boxed) -> Result<(), u32>) -> u32 {
    // SAFETY: as the caller says; it is shared by any thread, and freed by `close` alone.
    let boxed = unsafe { &*open.cast::<Boxed>() };
    // One the pipeline does not contain itself happens under the lock, which it leaves poisoned.
    contained(|| Ok(work(boxed))).map_or(FAILED, |done| done.err().unwrap_or(DONE))
}

extern "C" fn listing<S: Source>() -> Value {
    Value::text(mr_box::listing(&contained(|| assembled::<S>().and_then(|a| ports(&a.pipeline, &a.library)))))
}

/// A file whoever opened the box lent, as a node reads it.
struct Lent(mr_box::File);

impl mr_core::Bytes for Lent {
    fn size(&self) -> u64 {
        self.0.size()
    }
    fn read(&self, at: u64, into: &mut [u8]) -> Result<(), String> {
        self.0.read(at, into).then_some(()).ok_or_else(|| "it cannot be read".into())
    }
}

/// The files `host` lends, for a library a pipeline is compiled with.
fn lent(host: Host) -> mr_core::Host {
    mr_core::Host::new(move |name| {
        // SAFETY: a pipeline asks as it is compiled, which is while its box opens or is open.
        let file = unsafe { host.file(name) }?;
        Some(Arc::new(Lent(file)) as Arc<dyn mr_core::Bytes>)
    })
}

unsafe extern "C" fn open<S: Source>(host: Host, given: Text, from: *mut Open, why: *mut Value) -> *mut Open {
    let opened = contained(|| {
        if !from.is_null() {
            return Err("`from` is a box, and none goes on from another's state yet: only null is taken".into());
        }
        // SAFETY: the caller's text stands during the call.
        let given = unsafe { given.read() }?;
        let options = given.lines().filter(|l| !l.is_empty()).try_fold(Options::default(), |o, line| o.with_word(line))?;
        let mut a = assembled::<S>()?;
        a.library.lend(lent(host));
        let ports = ports(&a.pipeline, &a.library)?;
        Boxed::new(CompiledPipeline::compile_with(&a.pipeline, &a.library, options).map_err(|e| said(&e))?, ports)
    });
    match opened {
        Ok(boxed) => Box::into_raw(Box::new(boxed)).cast(),
        Err(text) => {
            // SAFETY: the caller has room there for a value; what it held is not read.
            unsafe { why.write(Value::text(text)) };
            ptr::null_mut()
        }
    }
}

unsafe extern "C" fn put(open: *mut Open, port: u32, value: Value) -> u32 {
    // SAFETY: as the interface says.
    unsafe { answer(open, |b| b.put(port, &value)) }
}

unsafe extern "C" fn take(open: *mut Open, port: u32, form: u32, wait: bool, into: *mut Value) -> u32 {
    // SAFETY: as the interface says; what `into` held is not read.
    unsafe { answer(open, |b| b.take(port, form, wait).map(|value| into.write(value))) }
}

unsafe extern "C" fn close(open: *mut Open) {
    // SAFETY: made of a box by `open` or `around`, and closed once.
    let boxed = unsafe { Box::from_raw(open.cast::<Boxed>()) };
    let _ = contained(|| {
        drop(boxed);
        Ok(())
    });
}

/// The source of a box opened around a pipeline compiled already: none.
struct Compiled;

impl Source for Compiled {
    fn builder() -> Builder {
        Builder::new(|_| Err("it was opened around a pipeline compiled before".into()))
    }
}

/// The five functions of a box of this process.
static HERE: Interface = interface::<Compiled>();

/// A box open around `compiled`, which has `ports` ([`ports()`]).
pub fn around(compiled: CompiledPipeline, ports: Vec<Port>) -> Result<Running, String> {
    let boxed = Box::into_raw(Box::new(Boxed::new(compiled, ports)?));
    // SAFETY: just opened, and handed to nobody else.
    Ok(unsafe { Running::of(&HERE, boxed.cast()) })
}

/// `work` done on the pipeline inside `running`, a box opened by [`around`]; its calls wait
/// meanwhile. Any other box, and one a crash left failed, is refused.
pub fn inside<T>(running: &Running, work: impl FnOnce(&mut CompiledPipeline) -> T) -> Result<T, String> {
    let (interface, open) = running.inside();
    if !ptr::eq(interface, &HERE) {
        return Err("a box of another file shows nothing of its inside".into());
    }
    // SAFETY: opened by `around`, and open as long as `running` is.
    let boxed = unsafe { &*open.cast::<Boxed>() };
    let mut inside = boxed.inside.lock().map_err(|_| "the box has failed")?;
    Ok(work(&mut inside.compiled))
}

/// The buffer a value on a device ([`DEVICE`]) is held by.
///
/// # Safety
/// It is of a box this library is the inside of, not of one in a file.
pub unsafe fn buffer(value: &Value) -> Option<mr_core::Buf> {
    // SAFETY: such a value points at the buffer it was made of (`Boxed::take`).
    value.handle().map(|at| Arc::clone(unsafe { &*at.cast::<mr_core::Buf>() }))
}
