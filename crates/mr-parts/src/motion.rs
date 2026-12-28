//! The motion of what is given, told from outside with the values it belongs to: every input node
//! whose type holds how a viewpoint moves ([`crate::Viewpoint`]) is told what led to its value from
//! those given before. Inputs are found by type; none is named. Whoever gives values one after the other tells it from here
//! ([`crate::flown::Given::moved`]); a value nobody tells says that nothing moves.
use mr_core::Port;
use std::{collections::HashMap, time::Duration};

/// What was given to each input node whose motion is told.
#[derive(Default)]
pub struct Told {
    /// By input node: the values given last, the newest first, and when that was given.
    given: HashMap<String, (Vec<Vec<u32>>, Duration)>,
    /// By input node: the terms its motion is told in, where its pipeline says.
    terms: HashMap<String, usize>,
}

impl Told {
    /// Field or knob `name` of input `input`, of `port`'s type, is `value`: heeded where it says in
    /// how many terms the motion is told.
    pub fn set(&mut self, input: &str, port: &Port, name: &str, value: f64) {
        if let Some(m) = crate::viewpoints().iter().find(|m| m.ty == port.ty && m.terms.name == name) {
            self.terms.insert(input.into(), m.terms.rounded(value) as usize);
        }
    }

    /// Tells `words`, the next value of input `input`, of `port`'s type, the motion that led
    /// to it, given `now`; `jumped`: it was set where it is. Nothing of a type holding none.
    pub fn tell(&mut self, input: &str, port: &Port, words: &mut [u32], now: Duration, jumped: bool) {
        let all = crate::viewpoints();
        let Some(m) = all.iter().find(|m| m.ty == port.ty) else { return };
        let terms = self.terms.get(input).copied().unwrap_or(m.terms.default_value() as usize);
        let (before, last) = self.given.entry(input.into()).or_insert((vec![], now));
        // Two values are never of one moment, and none lies further back than a moment can say.
        let passed = now.saturating_sub(*last).as_micros().clamp(1, 1 << 30) as u32;
        (m.tell)(words, before, passed, terms, jumped);
        *last = now;
        if jumped {
            before.clear();
        }
        if before.first().is_none_or(|b| b != words) {
            before.insert(0, words.to_vec());
            before.truncate(terms.max(1));
        }
    }
}
