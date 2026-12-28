//! How a node taking an edge of a type that is answered back ([`Port::back`]) has its part in
//! that: by strategies it states, or as a passive reader. There is no default: one stating neither
//! is refused by its name and its input's ([`misfit`]). What a side of such an edge says is an
//! output of its node instance ([`Port::says`]), and what the other side says an optional input
//! ([`Port::hears`]), whichever side it is; the system carries the one to the other
//! ([`crate::asking`]).
use super::*;
use crate::Choice;

/// How an input has its part in what is said back over an edge of its type ([`Port::back`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Receiver {
    /// It says nothing back and provides nothing: it takes what arrives.
    Passive,
    /// It says what it wants, by one of these strategies ([`crate::strategy`]).
    Strategies(Vec<Choice>),
}

/// What is said back over the edges of a type, as the type states it.
#[derive(Clone, Copy, Debug)]
pub enum SaidBack {
    /// It does not say: the library refuses the type ([`crate::asking::unstated`]).
    Unsaid,
    /// Nothing ([`Port::nothing_back`]).
    Nothing,
    /// Values of this type, as a port of it of a name ([`Port::back`](fn@Port::back)).
    By(fn(PortRole) -> Port),
}

impl SaidBack {
    /// The type of what is said, if anything is.
    pub fn port(self) -> Option<fn(PortRole) -> Port> {
        match self {
            SaidBack::By(port) => Some(port),
            SaidBack::Unsaid | SaidBack::Nothing => None,
        }
    }
}

/// How any receiver of an edge of a type may ask for what it wants ([`Port::asked_by`]).
pub struct AskedBy {
    /// The strategies one of them is picked of, at first the first.
    pub strategies: Vec<Choice>,
    /// What runs the one picked ([`Node::asks`](field@Node::asks)).
    pub runs: MakeAsking,
}

impl Port {
    /// A port of a type that is answered back (for the edge type's constructor): what its
    /// receivers say is of the type of `port`. Each input of the type states how it has its part
    /// in that ([`Port::passive`], [`Port::strategies`]).
    pub fn back(mut self, port: fn(PortRole) -> Port) -> Port {
        self.back = SaidBack::By(port);
        self
    }
    /// A port of a type over whose edges nothing is said back (for the edge type's constructor).
    pub fn nothing_back(mut self) -> Port {
        self.back = SaidBack::Nothing;
        self
    }
    /// A port of a type answered back whose receivers may ask by the strategies `asking` tells (for
    /// the edge type's constructor): so a node made for whatever type it is handed has them too
    /// ([`Node::asking`]).
    pub fn asked_by(mut self, asking: fn() -> AskedBy) -> Port {
        self.asked_by = Some(asking);
        self
    }
    /// An input that says nothing back over its edge ([`Receiver::Passive`]).
    pub fn passive(mut self) -> Port {
        self.receiver = Some(Receiver::Passive);
        self
    }
    /// An input that says back what it wants by one of the strategies `all`, at first
    /// the first of them ([`Receiver::Strategies`]).
    pub fn strategies(mut self, all: impl IntoIterator<Item = Choice>) -> Port {
        self.receiver = Some(Receiver::Strategies(all.into_iter().collect()));
        self
    }
    /// An output said to the other side of the edge at its node's port `port`, of a type answered
    /// back ([`Port::back`]): where `port` is an input, what the node wants of that edge's source;
    /// where it is an output, what the node says to its receivers with each value of it. Of an
    /// input's, it is said where every receiver of the edge that has strategies says something.
    pub fn says(mut self, port: &'static str) -> Port {
        self.says = Some(port);
        self
    }
    /// An input given what the other side of the edge at its node's port `port` says
    /// ([`Port::says`]); left unconnected, as wherever nothing is said, the node does without it.
    /// At an input `port` it is of the run of the value beside it; at an output, of the run before,
    /// what several receivers say made one ([`Port::together`]). It crosses as the edge's values
    /// do, so it takes an asynchronous edge too: in a run in which nothing new was said it may hold
    /// the empty value of its type, and what was said last goes on being so.
    pub fn hears(mut self, port: &'static str) -> Port {
        self.hears = Some(port);
        self.optional()
    }
    /// An input that hears, holding what is asked in every run while it stands, not alone in the run
    /// that first hears it: for a source that keeps nothing of who asks.
    pub fn standing_asked(mut self) -> Port {
        self.holds_asked = true;
        self
    }
    /// A port of a type whose values several makers say at once (for the edge type's constructor):
    /// `join` makes one of each maker's newest, in their stored form.
    pub fn together(mut self, join: ChangesJoin) -> Port {
        self.together = Some(join);
        self
    }
    /// A port of a type whose values ask by what their maker holds (for the edge type's
    /// constructor): `lacking` makes of one, in its stored form, what is asked by who holds nothing of
    /// that. A node told that readers begin over ([`crate::Anew`]) reads so what stands asked
    /// ([`Port::standing_asked`]), and gives them what they were given.
    pub fn asked_lacking(mut self, lacking: AskedLacking) -> Port {
        self.asked_lacking = Some(lacking);
        self
    }
}

impl Node {
    /// This node, each input of it that is answered back a passive reader: for one made for
    /// whatever type it is handed, which only takes what arrives.
    pub fn passive(mut self) -> Node {
        for i in 0..self.inputs.len() {
            if answered(&self.inputs[i], &self.outputs, false).is_some() {
                self.inputs[i].receiver = Some(Receiver::Passive);
            }
        }
        self
    }

    /// This node, each input of it that is answered back asking by the strategies its type
    /// states for any receiver ([`Port::asked_by`]), or a passive reader where it states none.
    pub fn asking(self) -> Node {
        let of = (0..self.inputs.len()).find_map(|i| Some((i, answered(&self.inputs[i], &self.outputs, false)?.asked_by?())));
        let mut c = self.passive();
        if let Some((i, AskedBy { strategies, runs })) = of {
            c.inputs[i] = c.inputs[i].clone().strategies(strategies);
            c.asks = Some(runs);
        }
        c
    }
}

/// The type taken by input `port` that is answered back: its own or, of a type of members, that of
/// a member its node reads or one of `outputs` carries, to any depth (`whole`: each member is).
fn answered(port: &Port, outputs: &[Port], whole: bool) -> Option<Port> {
    if port.back.port().is_some() {
        return Some(port.clone());
    }
    let parts = port.parts.as_ref().filter(|p| p.members)?;
    parts.parts.iter().enumerate().find_map(|(k, part)| {
        let states = |o: &Port| o.parts.as_ref().is_some_and(|p| p.parts.iter().any(|q| q.name == part.name));
        let whole = whole
            || port.reads.iter().any(|r| r.0 == part.name)
            || outputs.iter().any(|o| o.carries.contains(&port.name) && states(o));
        let within = || port.reads.iter().any(|r| r.0.split('.').next() == Some(part.name));
        if whole || within() { answered(&port.member(k), &[], whole) } else { None }
    })
}

/// Whether what is stated of port `named` is so of the port `port` of a pipeline's edge: that port
/// or a member of it.
pub(crate) fn is_at(named: &str, port: &str) -> bool {
    port.strip_prefix(named).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// Why `port` of `c`, said or heard over the edge at its port `named`, is of no such edge, if so.
fn beside_none(c: &Node, port: &Port, named: &str) -> Option<String> {
    let over = c.inputs.iter().chain(&c.outputs).find(|p| p.name == named);
    let Some(over) = over else { return Some(format!("`{named}`, which it has not")) };
    let Some(back) = answered(over, &c.outputs, false).or_else(|| answered(over, &[], true)).and_then(|of| of.back.port()) else {
        return Some(format!("`{named}`, over whose edges nothing is said back"));
    };
    let of = back(PortRole::UNNAMED);
    (of.ty != port.ty).then(|| format!("`{named}`, over whose edges {} is said, and it is of {}", of.category_name(), port.category_name()))
}

/// Why `c` says or hears wrongly what is said over its edges, if so: over no edge that is answered
/// back, as another type than is said there, or as a passive reader.
fn misheard(c: &Node) -> Option<String> {
    let says = c.outputs.iter().filter_map(|p| Some((p, p.says?)));
    says.clone()
        .find_map(|(p, named)| Some(format!("its output `{}` is said over {}", p.name, beside_none(c, p, named)?)))
        .or_else(|| {
            let mut hears = c.inputs.iter().filter_map(|p| Some((p, p.hears?)));
            hears.find_map(|(p, named)| Some(format!("its input `{}` hears what is said over {}", p.name, beside_none(c, p, named)?)))
        })
        .or_else(|| {
            let passive = |named: &str| c.inputs.iter().any(|i| i.name == named && i.receiver == Some(Receiver::Passive));
            says.clone().find(|(_, named)| passive(named)).map(|(p, named)| {
                format!("its output `{}` is said back over its input `{named}`, a passive reader, which says nothing", p.name)
            })
        })
}

/// Why an input of `c` does not state rightly how it has its part in what is said back over its
/// edge, if so, naming the input: it states nothing though its type is answered back, or something
/// though it is not, or no strategy, or one twice; or what it says or hears there is of no such edge.
pub(crate) fn misfit(c: &Node) -> Option<String> {
    let stated = c.inputs.iter().find_map(|p| {
        let said = |why: String| Some(format!("its input `{}` {why}", p.name));
        match (answered(p, &c.outputs, false), &p.receiver) {
            (Some(of), None) => {
                let back = of.back.port().map_or(String::new(), |b| b(PortRole::UNNAMED).category_name());
                said(format!(
                    "takes {}, whose receivers say {back} back, and states neither that it is a passive reader (`Port::passive`) nor its strategies (`Port::strategies`)",
                    of.category_name()
                ))
            }
            (None, Some(_)) => said(format!("states how it answers back, and nothing is said back over an edge of {} as it reads it", p.category_name())),
            (Some(_), Some(Receiver::Strategies(all))) => {
                let runs = || c.asks.is_some() || c.outputs.iter().any(|o| o.says == Some(p.name));
                match all.iter().enumerate().find(|(k, s)| all[..*k].iter().any(|t| t.name() == s.name())) {
                    Some((_, twice)) => said(format!("states the strategy `{}` twice", twice.name())),
                    None if all.is_empty() => said("states that it has strategies, and none of them".into()),
                    None if all.iter().any(|s| s.knob() != crate::strategy::STRATEGY) => said("states as a strategy a choice of something else".into()),
                    None if !runs() => said("states strategies, and nothing of its node runs the one picked (`Node::asks`)".into()),
                    None if c.inputs.iter().any(|q| q.name != p.name && matches!(q.receiver, Some(Receiver::Strategies(_)))) => {
                        said("states strategies, and so does another input of it: one knob picks one".into())
                    }
                    None => None,
                }
            }
            _ => None,
        }
    });
    stated.or_else(|| misheard(c))
}
