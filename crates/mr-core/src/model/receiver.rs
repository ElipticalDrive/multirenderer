//! How a component taking an edge of a type that is answered back ([`Port::back`]) has its part in
//! that: by strategies it states, or as a passive reader. There is no default: one stating neither
//! is refused by its name and its input's ([`misfit`]).
use super::*;

/// How an input has its part in what is said back over an edge of its type ([`Port::back`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receiver {
    /// It says nothing back and provides nothing: it takes what arrives.
    Passive,
    /// It says what it wants, by one of these strategies, each known by its name.
    Strategies(&'static [&'static str]),
}

impl Port {
    /// A port of a type that is answered back (for the edge type's constructor): what its
    /// receivers say is of the type of `port`. Each input of the type states how it has its part
    /// in that ([`Port::passive`], [`Port::strategies`]).
    pub fn back(mut self, port: fn(&'static str) -> Port) -> Port {
        self.back = Some(port);
        self
    }
    /// An input that says nothing back over its edge ([`Receiver::Passive`]).
    pub fn passive(mut self) -> Port {
        self.receiver = Some(Receiver::Passive);
        self
    }
    /// An input that says back what it wants by one of the strategies `names`
    /// ([`Receiver::Strategies`]).
    pub fn strategies(mut self, names: &'static [&'static str]) -> Port {
        self.receiver = Some(Receiver::Strategies(names));
        self
    }
}

impl Component {
    /// This component, each input of it that is answered back a passive reader: for one made for
    /// whatever type it is handed, which only takes what arrives.
    pub fn passive(mut self) -> Component {
        for i in 0..self.inputs.len() {
            if answered(&self.inputs[i], &self.outputs, false).is_some() {
                self.inputs[i].receiver = Some(Receiver::Passive);
            }
        }
        self
    }
}

/// The type taken by input `port` that is answered back: its own or, of a type of members, that of
/// a member its node reads or one of `outputs` carries, to any depth (`whole`: each member is).
fn answered(port: &Port, outputs: &[Port], whole: bool) -> Option<Port> {
    if port.back.is_some() {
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

/// Why an input of `c` does not state rightly how it has its part in what is said back over its
/// edge, if so, naming the input: it states nothing though its type is answered back, or something
/// though it is not, or no strategy, or one twice.
pub(crate) fn misfit(c: &Component) -> Option<String> {
    c.inputs.iter().find_map(|p| {
        let said = |why: String| Some(format!("its input `{}` {why}", p.name));
        match (answered(p, &c.outputs, false), p.receiver) {
            (Some(of), None) => {
                let back = of.back.map_or(String::new(), |b| b("").category_name());
                said(format!(
                    "takes {}, whose receivers say {back} back, and states neither that it is a passive reader (`Port::passive`) nor its strategies (`Port::strategies`)",
                    of.category_name()
                ))
            }
            (None, Some(_)) => said(format!("states how it answers back, and nothing is said back over an edge of {} as it reads it", p.category_name())),
            (Some(_), Some(Receiver::Strategies(names))) => match names.iter().enumerate().find(|(k, n)| names[..*k].contains(n)) {
                Some((_, twice)) => said(format!("states the strategy `{twice}` twice")),
                None if names.is_empty() => said("states that it has strategies, and none of them".into()),
                None => None,
            },
            _ => None,
        }
    })
}
