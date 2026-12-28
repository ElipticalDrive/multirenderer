//! A host that knows nothing but the interface: it loads a box and does what its arguments say, one
//! after another, going on after a refusal, a line for each.
//!
//! `host FILE [STEP...]`, a step one argument:
//! - `list`: the box's listing;
//! - `file NAME PATH`: lends every box opened from then on the bytes in PATH as its file NAME;
//! - `open GIVEN...`: opens it (closing the one open), given each `NAME=VALUE`;
//! - `put PORT FILE [LIKE]`: gives input PORT the words in FILE, said to be of the type of the port
//!   LIKE (PORT itself where it is not said);
//! - `set KNOB NUMBER`: sets a knob;
//! - `take PORT host|device [FILE]`: takes the next value of an output, its words into FILE.
//!
//! PORT is a port's name, or a number the box is asked for as it stands.
use std::{
    env, fs,
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use mr_box::{Bytes, DEVICE, File, HOST, Loaded, Running, Side, Value, listing};

/// Words given a box, counted as it lets go of them.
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

/// Bytes a box may read.
struct Held(Arc<Vec<u8>>);

impl Bytes for Held {
    fn size(&self) -> u64 {
        self.0.len() as u64
    }
    fn read(&self, at: u64, into: &mut [u8]) -> bool {
        let from = self.0.get(at as usize..).and_then(|from| from.get(..into.len()));
        from.map(|from| into.copy_from_slice(from)).is_some()
    }
}

struct Host {
    /// The files lent, by name.
    files: Vec<(String, Arc<Vec<u8>>)>,
    of: Loaded,
    open: Option<Running>,
    /// The words given to boxes, and of these how many were let go of.
    given: usize,
    let_go: Arc<AtomicUsize>,
}

impl Host {
    fn port(&self, side: Side, name: &str) -> Result<u32, String> {
        name.parse().ok().or_else(|| self.of.port(side, name)).ok_or(format!("the listing has no port `{name}`"))
    }

    fn running(&self) -> Result<&Running, String> {
        self.open.as_ref().ok_or("no box is open".into())
    }

    fn step(&mut self, step: &str) -> Result<String, String> {
        let words: Vec<&str> = step.split_whitespace().collect();
        match words[..] {
            ["list"] => Ok(listing(&Ok(self.of.ports.clone())).trim_end().into()),
            ["open", ref given @ ..] => {
                self.open = None;
                let files = self.files.clone();
                let lends = move |name: &str| files.iter().rev().find(|f| f.0 == name).map(|f| File::owning(Held(f.1.clone())));
                self.open = Some(self.of.open_lending(&given.join("\n"), Box::new(lends))?);
                Ok("open".into())
            }
            ["file", name, path] => {
                let bytes = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
                self.files.push((name.into(), Arc::new(bytes)));
                Ok("lent".into())
            }
            ["put", port, file, ref like @ ..] => {
                let bytes = fs::read(file).map_err(|e| format!("{file}: {e}"))?;
                let words = bytes.as_chunks().0.iter().map(|b| u32::from_ne_bytes(*b)).collect();
                let like = self.port(Side::In, like.first().unwrap_or(&port))?;
                let of = self.of.ports.get(like as usize).map_or(0, |p| p.of());
                let (at, running) = (self.port(Side::In, port)?, self.running()?);
                let value = Value::words(Counted(words, self.let_go.clone()), of);
                let put = running.put(at, value);
                self.given += 1;
                put.map(|()| "put".into()).map_err(|why| why.to_string())
            }
            ["set", knob, number] => {
                let number = number.parse().map_err(|_| format!("`{number}` is no number"))?;
                let port = self.port(Side::Knob, knob)?;
                self.running()?.put(port, Value::number(number)).map(|()| "set".into()).map_err(|why| why.to_string())
            }
            ["take", port, form, ref file @ ..] => {
                let form = if form == "device" { DEVICE } else { HOST };
                let port = self.port(Side::Out, port)?;
                let taken = self.running()?.take(port, form, true).map_err(|why| why.to_string())?;
                let value = taken.ok_or("nothing new")?;
                if let ([file], Some(bytes)) = (file, value.bytes()) {
                    fs::write(file, bytes).map_err(|e| format!("{file}: {e}"))?;
                }
                let form = if value.form() == DEVICE { "device" } else { "host" };
                Ok(format!("taken: {form}, run {}, {:?}, {} bytes", value.run(), value.extent(), value.len()))
            }
            _ => Err(format!("no step: `{step}`")),
        }
    }
}

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let of = match args.next().ok_or("host FILE [STEP...]".to_string()).and_then(Loaded::of) {
        Ok(of) => of,
        Err(why) => {
            println!("refused: {why}");
            return ExitCode::FAILURE;
        }
    };
    let mut host = Host { files: vec![], of, open: None, given: 0, let_go: Arc::default() };
    for step in args {
        match host.step(&step) {
            Ok(said) => println!("{said}"),
            Err(why) => println!("refused: {why}"),
        }
    }
    host.open = None;
    println!("let go of {} of {}", host.let_go.load(Ordering::Relaxed), host.given);
    ExitCode::SUCCESS
}
