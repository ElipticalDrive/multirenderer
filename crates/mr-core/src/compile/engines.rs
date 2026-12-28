//! The run's devices and APIs, and which of them each node instance runs on.

use std::sync::{Arc, Mutex, OnceLock};

use super::Call;
use crate::{Invalid, Library, Why, backend::{ApiFacts, Backend, OpenApi, Plan}, model::{Combine, Domain, Out, Write}};

/// A slot of the run's device configuration and the APIs (indices into the library's) that
/// can run on it.
pub(super) struct DeviceSlot {
    pub(super) name: &'static str,
    pub(super) apis: Vec<usize>,
}

/// The run's device configuration: every device slot some API of the library reaches on this
/// host, and the host's own.
pub(super) struct Devices {
    pub(super) slots: Vec<DeviceSlot>,
    pub(super) host: Option<usize>,
}

impl Devices {
    pub(super) fn of(lib: &Library) -> Devices {
        let mut d = Devices {
            slots: vec![],
            host: None,
        };
        for (a, (_, api)) in lib.apis().iter().enumerate() {
            for reach in (api.reaches)() {
                let i = match d.slots.iter().position(|s| s.name == reach.device) {
                    Some(i) => i,
                    None => {
                        d.slots.push(DeviceSlot {
                            name: reach.device,
                            apis: vec![],
                        });
                        d.slots.len() - 1
                    }
                };
                d.slots[i].apis.push(a);
            }
        }
        d.host = lib.system().and_then(|(_, on)| d.slots.iter().position(|s| s.name == on));
        d
    }
}

/// A back end once it is opened, and the lock held to open it.
#[derive(Default)]
struct OpenedOnce {
    opening: Mutex<()>,
    backend: OnceLock<Arc<dyn Backend>>,
}

/// A back end of this pipeline: an API on a device, opened once something read runs on it.
#[derive(Clone)]
pub(crate) struct Engine {
    pub(super) device: &'static str,
    pub(super) api: &'static str,
    pub(super) facts: ApiFacts,
    /// Its extension's code of the forms of types ([`crate::ApiDecl::forms`]).
    pub(super) forms: &'static [(&'static str, crate::FormCode)],
    /// Its extension's code of the combines types state ([`crate::ApiDecl::combines`]).
    pub(super) combines: &'static [(&'static str, crate::CombineCode)],
    open: OpenApi,
    /// Opened, by whichever of the pipelines holding it needs it first.
    opened: Arc<OpenedOnce>,
}

impl Engine {
    /// API `api` on `device`, not opened.
    pub(super) fn new(device: &'static str, (name, api): &(&'static str, crate::ApiDecl)) -> Engine {
        let (facts, forms, combines, open) = (api.facts, api.forms, api.combines, api.open.clone());
        Engine { device, api: name, facts, forms, combines, open, opened: Arc::default() }
    }

    /// Opens its device, if it is not open; or why that cannot be.
    pub(super) fn open(&self) -> Result<(), String> {
        let _one = self.opened.opening.lock().unwrap_or_else(|e| e.into_inner());
        if self.opened().is_none() {
            let backend: Arc<dyn Backend> = Arc::from((self.open)(self.device)?);
            super::keep::opened(self.device, self.api, self.facts.native, &backend);
            let _ = self.opened.backend.set(backend);
        }
        Ok(())
    }

    /// Its back end, if it is open.
    pub(super) fn opened(&self) -> Option<&Arc<dyn Backend>> {
        self.opened.backend.get()
    }

    /// Its back end, for what runs on it.
    pub(super) fn backend(&self) -> &Arc<dyn Backend> {
        self.opened().unwrap_or_else(|| panic!("{} is not open, and only what nothing reads stands there", self.on()))
    }

    /// Whether it can run function `writer` compiled into `reader`; not open, it is asked once it is.
    pub(super) fn can_fuse(&self, plan: &Plan, reader: Call, writer: Call) -> Result<(), String> {
        self.opened().map_or(Ok(()), |b| b.can_fuse(plan, reader, writer))
    }

    /// `the API on the device`, for messages.
    pub(super) fn on(&self) -> String {
        format!("`{}` on `{}`", self.api, self.device)
    }
}

/// The devices and APIs (indices) node instance `spec` runs on in a unit of `unit`'s devices: as it
/// states them, each defaulting only where one choice exists; one pair per device it names
/// (several split it), or one among all of its unit's. Where its node has code in none of
/// several APIs, the first of them and why it cannot run there, in `unfit`: a refusal if it is used.
/// Native APIs it has no code of its own for run it alike, as its node instance's object: where the
/// one the system runs in is among those of the system's device, that is the one.
pub(super) fn choose(
    lib: &Library,
    devices: &Devices,
    unit: &[usize],
    spec: &crate::pipeline::InstanceSpec,
    decl: &crate::Node,
    unfit: &mut Vec<Invalid>,
) -> Result<Vec<(usize, usize)>, Invalid> {
    let wrong = |e: String| Invalid::new(Why::Placement, &spec.id, e);
    if unit.is_empty() {
        return Err(wrong("its unit has no device (no API of the library reaches the host)".into()));
    }
    if spec.on.is_empty() {
        return choose_among(lib, devices, unit.to_vec(), spec, decl, unfit).map(|c| vec![c]);
    }
    let mut chosen = vec![];
    for d in &spec.on {
        let Some(&i) = unit.iter().find(|&&i| devices.slots[i].name == d) else {
            return Err(Invalid::new(Why::Unknown, &spec.id, format!("device `{d}` is not one of its unit's")));
        };
        if chosen.iter().any(|&(c, _)| c == i) {
            return Err(Invalid::new(Why::Twice, &spec.id, format!("device `{d}` given twice")));
        }
        chosen.push(choose_among(lib, devices, vec![i], spec, decl, unfit)?);
    }
    Ok(chosen)
}

/// Whether a device among `ds` has code for `decl` where node instance `spec` states its place: one
/// of the devices it names (any where it names none), in the API it names (any likewise).
pub(super) fn has_place(lib: &Library, devices: &Devices, ds: &[usize], spec: &crate::pipeline::InstanceSpec, decl: &crate::Node) -> bool {
    let named = |d: &&usize| spec.on.is_empty() || spec.on.iter().any(|n| n == devices.slots[**d].name);
    let fits = |a: &usize| spec.api.as_deref().is_none_or(|x| x == lib.apis()[*a].0) && lib.has_code(decl, lib.apis()[*a].0);
    ds.iter().filter(named).any(|&d| devices.slots[d].apis.iter().any(fits))
}

/// The device and API (indices) among devices `ds` for node instance `spec` ([`choose`]).
fn choose_among(
    lib: &Library,
    devices: &Devices,
    ds: Vec<usize>,
    spec: &crate::pipeline::InstanceSpec,
    decl: &crate::Node,
    unfit: &mut Vec<Invalid>,
) -> Result<(usize, usize), Invalid> {
    let wrong = |e: String| Invalid::new(Why::Placement, &spec.id, e);
    let described = |ds: &[usize]| {
        ds.iter()
            .map(|&d| {
                let apis: Vec<_> = devices.slots[d]
                    .apis
                    .iter()
                    .map(|&a| lib.apis()[a].0)
                    .collect();
                format!("`{}` supports {}", devices.slots[d].name, apis.join(", "))
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    let mut pairs = vec![];
    for &d in &ds {
        for &a in &devices.slots[d].apis {
            if spec.api.as_deref().is_none_or(|x| x == lib.apis()[a].0) {
                pairs.push((d, a));
            }
        }
    }
    if let (Some(api), true) = (&spec.api, pairs.is_empty()) {
        let which = if !spec.on.is_empty() {
            "its device"
        } else {
            "no device of its unit"
        };
        return Err(wrong(format!("{which} supports API `{api}` ({})", described(&ds))));
    }
    let mut fitting: Vec<_> = pairs
        .iter()
        .copied()
        .filter(|&(_, a)| lib.has_code(decl, lib.apis()[a].0))
        .collect();
    if let Some(((system, _), on)) = lib.system() {
        let there = |d: usize| devices.slots[d].name == on;
        if fitting.iter().any(|&(d, a)| there(d) && lib.apis()[a].0 == *system) {
            fitting.retain(|&(d, a)| {
                let (name, api) = &lib.apis()[a];
                name == system || !there(d) || !api.facts.native || decl.code(name).is_some()
            });
        }
    }
    match (fitting.as_slice(), pairs.as_slice()) {
        ([one], _) | ([], [one]) => Ok(*one),
        ([], several) => {
            let why = format!("`{}` has code in none of the APIs of its unit's devices ({})", spec.node, described(&ds));
            let first = several.first().copied();
            first.inspect(|_| unfit.push(Invalid::new(Why::Unfit, &spec.id, &why))).ok_or_else(|| Invalid::new(Why::Unfit, &spec.id, &why))
        }
        (many, _) => Err(wrong(format!(
            "several back ends fit; say which with `api` or `on` ({})",
            many.iter()
                .map(|&(d, a)| format!("`{}` on `{}`", lib.apis()[a].0, devices.slots[d].name))
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

/// Whether a node instance of node `c` can be split across devices: every function it runs is per
/// index of a grid (each call's result depends on its own index only, so shares of its cells can
/// run anywhere) and writes no state, and the type of each output states its split
/// ([`crate::Splitting`]); none runs its calls in bands ([`crate::FnDecl::band`]). On a work group
/// (`group`), per item of a set too: a piece of one is a set; and an output may be of a split type,
/// its join the one its bundle carries, refused where it carries none ([`crate::split`]). On a work
/// group and across devices alike, a function may scatter: each share writes the whole grid, and
/// the shares join by the scatter's combine through the stored form
/// ([`crate::Combine::join_words`]); refused, by name, where that combine depends on the order
/// values land in, or the output has no stored form.
pub(super) fn splits(c: &crate::Node, group: bool) -> Result<(), String> {
    let how = if group { "is put on a work group" } else { "is split across devices" };
    let over = if group { "a grid or a set" } else { "a grid" };
    for f in &c.functions {
        if f.band > 1 {
            return Err(format!(
                "{how}, and `{}` runs its calls in bands of {}, which share room and wait for each other on one unit",
                f.name, f.band
            ));
        }
        let per_index = (matches!(f.domain, Domain::Grid(_)) || group && matches!(f.domain, Domain::Items { .. }))
            && !f.writes_state()
            && f.writes
                .iter()
                .all(|w| matches!(w, Write::Output { how: Out::One | Out::Scatter(..), .. }));
        if f.domain != Domain::Open && !per_index {
            return Err(format!(
                "{how}, and `{}` is not a function over {over} writing one value per index or scattering, and no state",
                f.name
            ));
        }
        for w in &f.writes {
            let &Write::Output { port, how: Out::Scatter(combine, _) } = w else { continue };
            let (into, stored) = (c.outputs[port].name, c.outputs[port].stored);
            let why = match (combine, stored.and_then(|s| s.combine)) {
                _ if stored.is_none() => format!("its output `{into}` has no stored form, through which the shares of a scatter join"),
                (Combine::Stated, Some(s)) if s.ordered => {
                    format!("`{}` scatters into `{into}` by `{}`, which depends on the order values land in", f.name, s.name)
                }
                (Combine::Nearest | Combine::Unique | Combine::Stated, _) => continue,
            };
            return Err(format!("{how}, and {why}"));
        }
        for w in &f.writes {
            if let Write::Output {
                port,
                how: Out::One,
            } = *w
                && !group
                && c.outputs[port].splittings.is_empty()
            {
                return Err(format!(
                    "{how}, and its output `{}`: {}",
                    c.outputs[port].name,
                    crate::split::no_split(&c.outputs[port])
                ));
            }
        }
    }
    Ok(())
}
