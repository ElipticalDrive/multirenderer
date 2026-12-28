//! The library: the parts the system may use, and the makers of their declarations.
use super::*;

/// Gives a node's declaration.
pub type MakeNode = std::sync::Arc<dyn Fn() -> Node + Send + Sync>;

/// `f` held as a [`MakeNode`], the knobs of its strategies the node's
/// ([`crate::strategy`]), what its functions state by a role naming the port of it.
pub fn node_maker(f: impl Fn() -> Node + Send + Sync + 'static) -> MakeNode {
    std::sync::Arc::new(move || crate::model::strategy::with_knobs(f()).placed())
}

/// `f` held as a [`MakeNode`], its node of the node type whose placed node instance is `T`
/// ([`NodeType::is`](field@NodeType::is)).
pub fn node_of<T: Any>(f: impl Fn() -> Node + Send + Sync + 'static) -> MakeNode {
    node_maker(move || Node { is: Some(TypeId::of::<T>()), ..f() })
}

/// Makes a node in the dynamic code from its knobs ([`Node::new`]).
pub type MakeInstance = std::sync::Arc<dyn Fn(&Knobs) -> Box<dyn DynInstance> + Send + Sync>;

/// `f` held as a [`MakeInstance`].
pub fn instance_maker(f: impl Fn(&Knobs) -> Box<dyn DynInstance> + Send + Sync + 'static) -> MakeInstance {
    std::sync::Arc::new(f)
}

/// The parts the system may use: nodes, node types, edge types and APIs by name. The lists
/// change only through [`Library::nodes_mut`], [`Library::types_mut`], [`Library::edges_mut`],
/// [`Library::apis_mut`] and [`Library::choices_mut`], each drawing a new [`Library::identity`].
pub struct Library {
    /// The nodes by name; each makes its declaration.
    nodes: Vec<(&'static str, MakeNode)>,
    /// The node types by name ([`NodeType`]).
    types: Vec<(&'static str, MakeNodeType)>,
    /// The edge types by name, each with a port of every type it declares.
    edges: Vec<(&'static str, Vec<Port>)>,
    /// The APIs by name, as their parts declare them.
    apis: Vec<(&'static str, crate::ApiDecl)>,
    /// The choices a pipeline gives nodes of its own, by name ([`crate::choice`]).
    choices: Vec<(&'static str, crate::Choice)>,
    /// The number drawn when the lists above were made or last changed ([`Library::identity`]).
    identity: u64,
    /// Every declaration made once, kept while the library keeps the identity it was made at
    /// ([`Library::made`]).
    pub(crate) made: std::sync::Mutex<Option<std::sync::Arc<crate::meta::Made>>>,
    /// Each node's declaration as made, with the function it was made by: handed out
    /// while the library lists that function under that name ([`Library::node`]).
    pub(crate) declared:
        std::sync::Mutex<Vec<(&'static str, MakeNode, std::sync::Arc<Node>)>>,
    /// How many declarations this library has made so far ([`Library::nodes_made`]).
    pub(crate) made_count: std::sync::atomic::AtomicUsize,
    /// What the code of its parts is, as the build derived it ([`Library::code`]): shared with
    /// its copies until one changes it.
    code: std::sync::Arc<crate::far::Code>,
    /// What whoever compiles with it lends the nodes ([`Library::lend`]).
    host: crate::Host,
}

/// A copy keeps the identity (its lists are the same) and with it every declaration made so
/// far, each shared, not made again: a pipeline compiled anew from a running one compiles with a
/// copy of its library, and makes no declaration the first compile made (a function gives the
/// same declaration each time while it is listed under the same name).
impl Clone for Library {
    fn clone(&self) -> Library {
        let mut copy = Library::new(self.nodes.clone(), self.types.clone(), self.apis.clone());
        copy.edges = self.edges.clone();
        copy.choices = self.choices.clone();
        copy.identity = self.identity;
        copy.code = self.code.clone();
        copy.host = self.host.clone();
        copy.made = self.made.lock().unwrap_or_else(|e| e.into_inner()).clone().into();
        copy.declared = self.declared.lock().unwrap_or_else(|e| e.into_inner()).clone().into();
        copy
    }
}

/// A number no library has had yet in this process.
fn new_identity() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Library {
    /// The library of these parts.
    pub fn new(nodes: Vec<(&'static str, MakeNode)>, types: Vec<(&'static str, MakeNodeType)>, apis: Vec<(&'static str, crate::ApiDecl)>) -> Library {
        let identity = new_identity();
        let (made, declared, made_count) = Default::default();
        Library { nodes, types, edges: vec![], apis, choices: vec![], identity, made, declared, made_count, code: Default::default(), host: Default::default() }
    }

    /// It, its edge types being `edges`, by name, each with a port of every type it declares.
    pub fn with_edges(mut self, edges: Vec<(&'static str, Vec<Port>)>) -> Library {
        *self.edges_mut() = edges;
        self
    }

    /// It, its parts' code being `code` ([`Library::code`]).
    pub fn with_code(mut self, code: impl Into<std::sync::Arc<crate::far::Code>>) -> Library {
        self.code = code.into();
        self
    }

    /// What the code of its parts is, as the build derived it: what a far machine running them
    /// is held to ([`crate::far::identity`]). None known of a library made by hand.
    pub fn code(&self) -> &crate::far::Code {
        &self.code
    }

    /// Its parts' code to change in place (a pipeline's own nodes added): which lists it
    /// has is not changed by it.
    pub fn code_mut(&mut self) -> &mut crate::far::Code {
        std::sync::Arc::make_mut(&mut self.code)
    }

    /// Which lists this library has: a number drawn process-wide when it was made and anew at
    /// each change of its lists; a copy keeps it. Two libraries of one identity list the same
    /// nodes, node types, edge types, APIs and choices.
    pub fn identity(&self) -> u64 {
        self.identity
    }

    /// The nodes by name; each makes its declaration.
    pub fn nodes(&self) -> &[(&'static str, MakeNode)] {
        &self.nodes
    }

    /// The node types by name ([`NodeType`]).
    pub fn types(&self) -> &[(&'static str, MakeNodeType)] {
        &self.types
    }

    /// The edge types by name, each with a port of every type it declares. What walks over edge
    /// types goes over [`crate::meta::Made::edges`], which holds their members too.
    pub fn edges(&self) -> &[(&'static str, Vec<Port>)] {
        &self.edges
    }

    /// The APIs by name, as their parts declare them.
    pub fn apis(&self) -> &[(&'static str, crate::ApiDecl)] {
        &self.apis
    }

    /// The choices a compiled pipeline gives nodes of its own, by the names its pipeline has for
    /// them ([`crate::choice`]): none of a library no pipeline is assembled with.
    pub fn choices(&self) -> &[(&'static str, crate::Choice)] {
        &self.choices
    }

    /// The names of the APIs calling native code, in the order listed.
    pub fn native_apis(&self) -> Vec<&'static str> {
        self.apis.iter().filter(|(_, a)| a.facts.native).map(|(n, _)| *n).collect()
    }

    /// The nodes to change in place; the library draws a new identity.
    pub fn nodes_mut(&mut self) -> &mut Vec<(&'static str, MakeNode)> {
        self.identity = new_identity();
        &mut self.nodes
    }

    /// Where the system itself runs: the native API saying so and its device
    /// ([`crate::Reach::host`]), which one API of a library states, wherever it is listed.
    pub fn system(&self) -> Option<(&(&'static str, crate::ApiDecl), &'static str)> {
        let on = |a: &crate::ApiDecl| (a.reaches)().into_iter().find(|r| r.host).map(|r| r.device);
        self.apis.iter().filter(|(_, a)| a.facts.native).find_map(|a| Some((a, on(&a.1)?)))
    }

    /// The node types to change in place; the library draws a new identity.
    pub fn types_mut(&mut self) -> &mut Vec<(&'static str, MakeNodeType)> {
        self.identity = new_identity();
        &mut self.types
    }

    /// The edge types to change in place; the library draws a new identity.
    pub fn edges_mut(&mut self) -> &mut Vec<(&'static str, Vec<Port>)> {
        self.identity = new_identity();
        &mut self.edges
    }

    /// The APIs to change in place; the library draws a new identity.
    pub fn apis_mut(&mut self) -> &mut Vec<(&'static str, crate::ApiDecl)> {
        self.identity = new_identity();
        &mut self.apis
    }

    /// The choices to change in place; the library draws a new identity.
    pub fn choices_mut(&mut self) -> &mut Vec<(&'static str, crate::Choice)> {
        self.identity = new_identity();
        &mut self.choices
    }

    /// What is compiled with it, and with its copies, is lent what `host` has from now on: the files
    /// its nodes state ([`Node::files`]).
    pub fn lend(&mut self, host: crate::Host) {
        self.host = host;
    }

    /// What it lends.
    pub(crate) fn host(&self) -> &crate::Host {
        &self.host
    }

    /// How many node declarations this library has made so far (a copy starts at zero:
    /// what it was copied with is not counted).
    pub fn nodes_made(&self) -> usize {
        self.made_count.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The declaration of node `name`, if the library has it: made once, kept while the
    /// library lists the same function under that name, made anew when it lists another. Of a stem,
    /// what its siblings are together ([`Library::siblings`]).
    pub fn node(&self, name: &str) -> Option<Node> {
        self.nodes
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(n, f)| self.declaration(n, f))
            .or_else(|| self.stem(name))
    }

    /// The declaration `f` makes, listed as `name`: made once while it is listed so. The kept
    /// entry holds `f` itself, so no other function can come to share its address.
    pub(crate) fn declaration(&self, name: &'static str, f: &MakeNode) -> Node {
        let lock = || self.declared.lock().unwrap_or_else(|e| e.into_inner());
        let kept = lock().iter().find(|(n, g, _)| *n == name && std::sync::Arc::ptr_eq(g, f)).map(|e| e.2.clone());
        if let Some(c) = kept {
            return (*c).clone();
        }
        // Made outside the lock: a maker may ask the library itself.
        self.made_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let c = Node { listed: Some(name), ..f() };
        let mut declared = lock();
        declared.retain(|(n, _, _)| *n != name);
        declared.push((name, f.clone(), std::sync::Arc::new(c.clone())));
        c
    }

    /// Whether a node of `decl` can be put in API `api`: every function it runs itself (all but
    /// its open functions) runs there ([`Node::runs_in`], the compiler's own decision), and
    /// unless native it gives code text there even when it runs none itself. Its open functions
    /// run where their callers do, so they are asked of the callers' place ([`Library::open_in`]).
    /// One written for one API is put there alone, a stem where one of its siblings is; what says
    /// back what it wants, given it by its edge type and running apart, is no code of that API and
    /// goes where its own is.
    pub fn has_code(&self, decl: &Node, api: &str) -> bool {
        if let Some(stem) = decl.stem.filter(|_| decl.is_stem()) {
            return self.siblings(stem).iter().any(|c| c.api == Some(api) && self.has_code(c, api));
        }
        if decl.api != Some(api) && decl.keeps_to_its_api() {
            return false;
        }
        let Some((_, a)) = self.apis.iter().find(|(n, _)| *n == api) else { return false };
        (a.facts.native || decl.code(api).is_some()) && self.runs(decl, api, |f| f.domain != Domain::Open)
    }

    /// The knobs a node instance of `decl` has: its node's own, then those the system gives a node
    /// instance ([`NODE_KNOBS`]) it can have a use for: a node that runs a function itself in an
    /// API that is not native, whose calls the host submits.
    pub fn node_knobs(&self, decl: &Node) -> Vec<KnobDecl> {
        let submitted = decl.functions.iter().any(|f| f.domain != Domain::Open)
            && self.apis.iter().any(|(name, a)| !a.facts.native && self.has_code(decl, name));
        decl.knobs.iter().chain(if submitted { NODE_KNOBS } else { &[] }).copied().collect()
    }

    /// Whether every open function of `decl` runs in API `api` ([`Node::runs_in`]): then
    /// callers there may call them.
    pub(crate) fn open_in(&self, decl: &Node, api: &str) -> bool {
        self.runs(decl, api, |f| f.domain == Domain::Open)
    }

    /// Whether the library has API `api` and every function of `decl` that `which` holds runs
    /// in it.
    fn runs(&self, decl: &Node, api: &str, which: impl Fn(&FnDecl) -> bool) -> bool {
        let Some((name, api)) = self.apis.iter().find(|(n, _)| *n == api) else { return false };
        let native = api.facts.native;
        let mut asked = (0..decl.functions.len()).filter(|&f| which(&decl.functions[f]));
        asked.all(|f| decl.runs_in(f, name, native))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn maker() -> MakeNode {
        node_maker(|| unreachable!("no declaration is asked"))
    }

    #[test]
    fn every_change_draws_a_new_identity_and_a_read_or_a_copy_does_not() {
        let mut lib = Library::new(vec![("a", maker())], vec![], vec![]);
        let other = Library::new(vec![("a", maker())], vec![], vec![]);
        assert_ne!(lib.identity(), other.identity(), "each library its own number");
        let was = lib.identity();
        let _ = (lib.nodes().len(), lib.types().len(), lib.edges().len(), lib.apis().len());
        let _ = lib.listed("a");
        assert_eq!(lib.identity(), was, "a read keeps it");
        assert_eq!(lib.clone().identity(), was, "a copy keeps it");
        let mut seen = vec![was];
        let mut changed = |lib: &Library, how: &str| {
            assert!(!seen.contains(&lib.identity()), "{how} draws a new identity");
            seen.push(lib.identity());
        };
        lib.nodes_mut().push(("b", maker()));
        changed(&lib, "nodes_mut");
        lib.types_mut().clear();
        changed(&lib, "types_mut");
        lib.edges_mut().clear();
        changed(&lib, "edges_mut");
        lib.apis_mut().clear();
        changed(&lib, "apis_mut");
        lib.choices_mut().clear();
        changed(&lib, "choices_mut");
    }
}
