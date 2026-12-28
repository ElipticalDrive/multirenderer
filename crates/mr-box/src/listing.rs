//! What a box says of its ports, as text: a line for each, in the order of their numbers, its
//! columns parted by tabs: the side, the name, the type, the parts of the type its values hold
//! (parted by spaces), the type's number, the words of one element; of a knob then its value as the box opens, the
//! least and the most worth setting. A box whose pipeline is not made lists no port but says why
//! ([`UNMADE`]).
use crate::type_number;

/// Which side of a box a port is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    In,
    /// An input whose value is one number.
    Knob,
    Out,
}

/// The sides by name.
const SIDES: [(Side, &str); 3] = [(Side::In, "in"), (Side::Knob, "knob"), (Side::Out, "out")];

/// What the first column of the one line says where the pipeline is not made; the second says why.
const UNMADE: &str = "unmade";

/// What a knob says of its values.
#[derive(Clone, Debug, PartialEq)]
pub struct Knob {
    /// Its value as the box opens.
    pub value: f64,
    /// The least and the most worth setting; no clamp.
    pub range: [f64; 2],
}

/// A port of a box.
#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    pub side: Side,
    pub name: String,
    /// The name of its edge type; [`Port::NUMBER`] of a knob.
    pub ty: String,
    /// The parts of its type its values hold, by name.
    pub parts: Vec<String>,
    /// The words of one element of a value.
    pub words: usize,
    /// Of a [`Side::Knob`].
    pub knob: Option<Knob>,
}

impl Port {
    /// The type of a knob's value: one `f64`.
    pub const NUMBER: &str = "number";

    /// The number a value of it says it is of.
    pub fn of(&self) -> u64 {
        type_number(&self.ty, &self.parts)
    }
}

/// The listing of a box whose ports are `ports`, or whose pipeline is not made, and why.
pub fn listing(ports: &Result<Vec<Port>, String>) -> String {
    let line = |p: &Port| {
        let side = SIDES.iter().find(|s| s.0 == p.side).expect("every side is named").1;
        let mut line = format!("{side}\t{}\t{}\t{}\t{:016x}\t{}", p.name, p.ty, p.parts.join(" "), p.of(), p.words);
        if let Some(k) = &p.knob {
            line.push_str(&format!("\t{}\t{}\t{}", k.value, k.range[0], k.range[1]));
        }
        line + "\n"
    };
    match ports {
        Ok(ports) => ports.iter().map(line).collect(),
        Err(why) => format!("{UNMADE}\t{}\n", why.replace('\n', "; ")),
    }
}

/// The ports `text` ([`listing()`]) lists, by number, or why there are none.
pub fn listed(text: &str) -> Result<Vec<Port>, String> {
    text.lines().map(|line| port(line).unwrap_or_else(|| Err(format!("no line of a listing: `{line}`")))).collect()
}

/// The port of `line`, or why its pipeline is not made; `None`: it is no line of a listing.
fn port(line: &str) -> Option<Result<Port, String>> {
    let columns: Vec<&str> = line.split('\t').collect();
    if let [UNMADE, why] = columns[..] {
        return Some(Err(why.into()));
    }
    let [side, name, ty, parts, of, words, knob @ ..] = &columns[..] else { return None };
    let side = SIDES.iter().find(|s| s.1 == *side)?.0;
    let knob = match (side, knob) {
        (Side::Knob, [value, least, most]) => Some(Knob { value: value.parse().ok()?, range: [least.parse().ok()?, most.parse().ok()?] }),
        (Side::In | Side::Out, []) => None,
        _ => return None,
    };
    let parts = parts.split_whitespace().map(String::from).collect();
    let port = Port { side, name: name.to_string(), ty: ty.to_string(), parts, words: words.parse().ok()?, knob };
    (u64::from_str_radix(of, 16).ok()? == port.of()).then_some(Ok(port))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listing_is_read_as_it_was_written() {
        let port = |side, name: &str, parts: &[&str], knob| {
            let parts = parts.iter().map(|p| p.to_string()).collect();
            Port { side, name: name.into(), ty: "a type".into(), parts, words: 3, knob }
        };
        let knob = Knob { value: 0.1, range: [f64::NEG_INFINITY, 1e300] };
        let ports = Ok(vec![port(Side::In, "a.b", &["x", "y"], None), port(Side::Knob, "k", &[], Some(knob)), port(Side::Out, "o", &[], None)]);
        assert_eq!(listed(&listing(&ports)), ports);
        assert_eq!(listed(&listing(&Err("one\ntwo".into()))), Err("one; two".into()));
        assert!(listed("in\tname\n").is_err());
        let other = listing(&ports).replacen("a type", "b type", 1);
        assert!(listed(&other).is_err(), "a type's number of another type");
    }
}
