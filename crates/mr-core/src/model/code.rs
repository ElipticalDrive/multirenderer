//! What the code of a library's parts is ([`Code`]), as its build derives it.

/// What the code of a library's parts is, as the build derives it (a library's, [`crate::Library::code`]):
/// each part's digest by name (a part: a node's directory, an edge type's, a module the parts
/// share, the core, a pipeline's source), per node, by name, the parts it runs, its own
/// first, the parts every pipeline runs (the core, whose nodes too run there), and the
/// features the library was built with. Its texts as compared, two checkouts of the same source
/// agree on every machine, wherever they lie.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Code {
    /// Each part's digest, by name.
    pub parts: Vec<(String, String)>,
    /// Per node, by name, the parts it runs.
    pub runs: Vec<(String, Vec<String>)>,
    /// The parts every pipeline runs.
    pub always: Vec<String>,
    /// The cargo features the library was built with, by name, sorted.
    pub features: Vec<String>,
}

impl Code {
    /// The code of parts `parts` (by name, each one's digest), nodes running `runs`, every
    /// pipeline `always`, built with `features`.
    pub fn of(
        parts: &[(&str, &str)],
        runs: &[(&str, &[&str])],
        always: &[&str],
        features: &[&str],
    ) -> Code {
        let owned = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Code {
            parts: parts.iter().map(|(p, d)| (p.to_string(), d.to_string())).collect(),
            runs: runs.iter().map(|(c, r)| (c.to_string(), owned(r))).collect(),
            always: owned(always),
            features: owned(features),
        }
    }

    /// The parts node `node` runs, where they are known.
    pub fn runs(&self, node: &str) -> Option<&[String]> {
        self.runs.iter().rev().find(|(c, _)| c == node).map(|(_, r)| &r[..])
    }

    /// The digest of part `part`, where it is known.
    pub fn digest(&self, part: &str) -> Option<&str> {
        self.parts.iter().find(|(p, _)| p == part).map(|(_, d)| d.as_str())
    }
}
