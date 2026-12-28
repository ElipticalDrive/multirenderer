//! Roles: what a node names its inputs and outputs by. A node type gives each use of what comes
//! in or goes out a name, a value of its `In` or `Out` ([`node_type!`](crate::node_type)); a
//! node's ports are made with those, its functions state their reads, writes and grids by them,
//! and its node instances' code reads and writes by them ([`Io::read`], [`Io::write`]). So the
//! order its ports are listed in says nothing.
//!
//! The core knows an input by its place among those of its node. A fact stated by a role holds
//! the role where that place is to stand until the node is made
//! ([`node_maker`](crate::node_maker)), which knows its ports; one of a role it gave no port
//! is refused where the node's declaration is checked, naming both ([`Node::misnamed`]).
//!
//! A part of no node type (a generator, a node instance of a pipeline's own) states its roles
//! itself ([`roles!`](crate::roles)). Code going over the ports of any node, whatever its type,
//! names one by the port ([`Port::role`]).
use super::*;
use std::sync::{Mutex, PoisonError};

/// A use of an input or an output, as a node type names it: its name, and nothing else.
pub trait Role: Copy {
    /// Its name: that of the port it is given.
    fn name(self) -> &'static str;
}

/// A role of an input.
pub trait InputRole: Role {
    /// A function's read of the input, the way `how` says.
    fn read(self, how: Access) -> Read {
        Read::Input { input: unplaced(self.name()), how }
    }
    /// The size of a grid, stated from the input's value by `shape` ([`GridSize::Extent`]).
    fn extent(self, shape: &'static Shape) -> GridSize {
        GridSize::Extent { input: unplaced(self.name()), shape }
    }
    /// The role of the member `k` of the input, a list ([`crate::lists`]).
    fn member(self, k: usize) -> PortRole {
        PortRole(crate::members::name(self.name(), &k.to_string()))
    }
    /// A function's domain over the items of the set the input carries ([`Domain::Items`]).
    fn items(self) -> Domain {
        Domain::Items { input: unplaced(self.name()) }
    }
}

/// A role of an output.
pub trait OutputRole: Role {
    /// A function's write of the output, the way `how` says.
    fn write(self, how: Out) -> Write {
        Write::Output { port: unplaced(self.name()), how }
    }
}

/// The role of a port met as a value: what code going over the ports of any node names one by
/// ([`Port::role`]), and what a node instance keeps of the members it was made with
/// ([`Knobs::member_read`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PortRole(&'static str);

impl PortRole {
    /// Of a port that stands for its type alone, of no node's: it has no name.
    pub const UNNAMED: PortRole = PortRole("");

    /// The role of the port named `name`.
    pub(crate) fn of(name: &'static str) -> PortRole {
        PortRole(name)
    }
}

impl Role for PortRole {
    fn name(self) -> &'static str {
        self.0
    }
}

impl InputRole for PortRole {}

/// The core's own tests name a role by its text.
#[cfg(test)]
impl Role for &'static str {
    fn name(self) -> &'static str {
        self
    }
}

#[cfg(test)]
impl InputRole for &'static str {}

#[cfg(test)]
impl OutputRole for &'static str {}

impl OutputRole for PortRole {}

impl Port {
    /// Its role: what a fact or a node instance's code of its node names it by.
    pub fn role(&self) -> PortRole {
        PortRole(self.name)
    }
}

/// The roles of a part of no node type: its inputs' the values of an enum `In`, its outputs' those of
/// an enum `Out`, as [`node_type!`](crate::node_type) makes them of a node type's; each with the type
/// its edge carries where the node's functions are read from their signatures
/// ([`TakesEdge`], [`GivesEdge`]): `volume: voxel_volume::Value`.
///
/// ```
/// mr_core::roles! { in { changes, r#in } out { volume } }
/// # fn main() {
/// use mr_core::Role;
/// assert_eq!([In::changes.name(), In::r#in.name(), Out::volume.name()], ["changes", "in", "volume"]);
/// # }
/// ```
#[macro_export]
macro_rules! roles {
    ($(in { $($input:ident $(: $takes:ty)?),* $(,)? })? $(out { $($output:ident $(: $gives:ty)?),* $(,)? })?) => {
        $($crate::roles!(@side In InputRole "an input" $($input)*);)?
        $($crate::roles!(@side Out OutputRole "an output" $($output)*);)?
        $($($(impl $crate::TakesEdge<{ In::$input as usize }> for In { type Edge = $takes; })?)*)?
        $($($(impl $crate::GivesEdge<{ Out::$output as usize }> for Out { type Edge = $gives; })?)*)?
    };
    (@side $of:ident $side:ident $what:literal $($role:ident)*) => {
        #[doc = concat!("What a node names ", $what, " by.")]
        #[allow(non_camel_case_types, dead_code)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $of {
            $(
                #[doc = concat!("The role `", stringify!($role), "`.")]
                $role,
            )*
        }

        impl $crate::Role for $of {
            fn name(self) -> &'static str {
                match self {
                    // A role named as a word of Rust is written `r#in`.
                    $($of::$role => {
                        const NAME: &str = stringify!($role);
                        NAME.strip_prefix("r#").unwrap_or(NAME)
                    })*
                }
            }
        }

        impl $crate::$side for $of {}
    };
}

/// Set in what stands for a place while it holds a role: no node has so many ports.
const HOLDS_ROLE: usize = 1 << (usize::BITS - 1);

/// The names of the roles held so far, each once: a place holds the index of one.
static HELD: Mutex<Vec<&'static str>> = Mutex::new(vec![]);

/// The role named `name`, held where a place is to stand.
pub(super) fn unplaced(name: &'static str) -> usize {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let at = held.iter().position(|n| *n == name).unwrap_or_else(|| {
        held.push(name);
        held.len() - 1
    });
    HOLDS_ROLE | at
}

/// The name of the role held in `place`; none in one that is a place.
fn held(place: usize) -> Option<&'static str> {
    let held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    (place & HOLDS_ROLE != 0).then(|| held[place & !HOLDS_ROLE])
}

/// The place among `ports` of the one named `name`.
pub(super) fn place(ports: &[Port], name: &str) -> Option<usize> {
    ports.iter().position(|p| p.name == name)
}

/// The place of the port of `ports` whose role `at` holds put there; or the role, where none has it.
fn put(ports: &[Port], at: &mut usize) -> Result<(), &'static str> {
    if let Some(role) = held(*at) {
        *at = place(ports, role).ok_or(role)?;
    }
    Ok(())
}

impl Node {
    /// It, each fact of its functions stated by a role naming the place of its port of that role. One
    /// of a role it gave no port is taken out, and why it is refused kept
    /// ([`Node::misnamed`]): so whatever reads its facts meets places alone.
    pub(crate) fn placed(mut self) -> Node {
        for o in &mut self.outputs {
            if let Some(GridSize::Extent { input, .. }) = &mut o.extent
                && let Err(role) = put(&self.inputs, input)
            {
                self.misnamed.get_or_insert_with(|| format!("its output `{}` names its extent's input by the role `{role}`, and it has no input of that role", o.name));
                o.extent = None;
            }
        }
        for f in &mut self.functions {
            let mut none: Option<(&str, &str)> = None;
            let mut found = |what, r: Result<(), &'static str>| r.map_err(|role| none = none.or(Some((what, role)))).is_ok();
            f.reads.retain_mut(|r| match r {
                Read::Input { input, .. } => found("input", put(&self.inputs, input)),
                Read::State => true,
            });
            f.writes.retain_mut(|w| match w {
                Write::Output { port, how } | Write::Unread { port, how } => {
                    let sized = match how {
                        Out::Whole(GridSize::Extent { input, .. }) => put(&self.inputs, input),
                        _ => Ok(()),
                    };
                    found("input", sized) && found("output", put(&self.outputs, port))
                }
                Write::State => true,
            });
            let over = match &mut f.domain {
                Domain::Items { input } | Domain::Grid(GridSize::Extent { input, .. }) => put(&self.inputs, input),
                Domain::Grid(GridSize::Knobs(_)) | Domain::Once | Domain::Open => Ok(()),
            };
            if !found("input", over) {
                f.domain = Domain::Once;
            }
            if let Some((what, role)) = none {
                self.misnamed.get_or_insert_with(|| format!("`{}` names its {what} by the role `{role}`, and it has no {what} of that role", f.name));
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::call;
    use subtracts::{In, Out, Subtracts, node_type};

    /// Gives its input `less` taken from its input `from`.
    struct Less;

    impl DynInstance for Less {
        fn call(&mut self, _: usize, io: &mut Io) {
            let less = io.read_if::<u32>(In::less).copied().unwrap_or(0);
            let left = io.read::<u32>(In::from) - less;
            io.write(Out::left, left);
        }
    }

    #[allow(dead_code, reason = "no pipeline places a node instance of it")]
    mod subtracts {
        crate::node_type! {
            Subtracts: "Takes one number from another.";
            takes { from: u32 }
            roles { less: u32, size: Vec<u32> }
            gives { left: u32 }
            roles { rest: u32 }
            fields: &[crate::MetaField::IS_COMPARED],
        }
    }

    fn of(inputs: Vec<Port>, reads: Vec<Read>, write: Write) -> Node {
        let functions = vec![FnDecl { reads, writes: vec![write], ..FnDecl::new("subtract", Domain::Once) }];
        Node { inputs, outputs: vec![Port::of::<u32>(Out::left.name())], functions, doc: "", ..Node::new(instance_maker(|_| Box::new(Less))) }
    }

    fn whole() -> Write {
        Out::left.write(crate::Out::One)
    }

    fn numbers() -> Vec<Port> {
        vec![Port::of::<u32>(In::from.name()), Port::of::<u32>(In::less.name()).optional()]
    }

    fn reads() -> Vec<Read> {
        vec![In::from.read(Access::AtAny), In::less.read(Access::AtAny)]
    }

    /// A node's facts and its node instances' code find each input by its role wherever it is
    /// listed.
    #[test]
    fn inputs_listed_in_reverse_give_the_same_output() {
        let given = |c: &Node| {
            let value = |name: &str| Box::new(if name == "from" { 9u32 } else { 2 }) as Value;
            let values: Vec<Value> = c.inputs.iter().map(|p| value(p.name)).collect();
            let out = call(c, &values.iter().map(Some).collect::<Vec<_>>()).expect("it runs");
            *out[0].as_ref().and_then(|v| v.downcast_ref::<u32>()).expect("a number")
        };
        let listed = of(numbers(), reads(), whole());
        let reversed = of(numbers().into_iter().rev().collect(), reads(), whole());
        assert_eq!((given(&listed), given(&reversed)), (7, 7));
        let read = |c: Node| c.placed().functions[0].reads.clone();
        let at = |input| Read::Input { input, how: Access::AtAny };
        assert_eq!((read(listed), read(reversed)), (vec![at(0), at(1)], vec![at(1), at(0)]));
    }

    /// A grid's size and a set run over are found by role as a read is, also a scatter's.
    #[test]
    fn a_domain_and_a_grid_are_found_by_role() {
        const ROW: Shape = Shape::new("row", |w| [w.len() as u32, 1]);
        let inputs = || vec![Port::of::<u32>(In::from.name()), Port::of::<Vec<u32>>(In::size.name())];
        let size = GridSize::Extent { input: 1, shape: &ROW };
        let mut c = of(inputs(), vec![], Out::left.write(crate::Out::Scatter(Combine::Unique)));
        c.outputs[0].extent = Some(In::size.extent(&ROW));
        c.functions[0].domain = In::size.items();
        c.functions.push(FnDecl::new("over", Domain::Grid(In::size.extent(&ROW))));
        let c = c.placed();
        assert_eq!(c.functions[0].domain, Domain::Items { input: 1 });
        assert_eq!(c.functions[0].writes, [Write::Output { port: 0, how: crate::Out::Scatter(Combine::Unique) }]);
        assert_eq!(c.outputs[0].extent, Some(size));
        assert_eq!(c.functions[1].domain, Domain::Grid(size));
    }

    /// A fact stated by a role the node gave no port is refused by the function's name and the
    /// role's, where the library lists it and where it is run alone; so is a node instance's own
    /// read of one.
    #[test]
    fn a_role_without_a_port_is_refused_by_name() {
        let missing = of(vec![Port::of::<u32>(In::from.name())], reads(), whole());
        let unwritten = of(numbers(), reads(), Out::rest.write(crate::Out::One));
        for (c, says) in [(missing, "`subtract` names its input by the role `less`"), (unwritten, "`subtract` names its output by the role `rest`")] {
            let values: Vec<Value> = c.inputs.iter().map(|_| Box::new(1u32) as Value).collect();
            let alone = call(&c, &values.iter().map(Some).collect::<Vec<_>>()).expect_err(says);
            assert!(alone.contains(says), "{alone}");
            let made = node_of::<Subtracts<'static>>(move || Node { meta: &[("is", "reference")], ..c.clone() });
            let lib = Library::new(vec![("subtracts", made)], vec![("subtraction", node_type)], vec![]);
            let refused = crate::meta::refused(&lib);
            assert!(refused.iter().any(|r| r.contains("`subtracts`") && r.contains(says)), "{refused:?}");
        }
        let unstated = of(vec![Port::of::<u32>(In::from.name())], vec![In::from.read(Access::AtAny)], whole());
        let one: Value = Box::new(1u32);
        let read = call(&unstated, &[Some(&one)]).expect_err("the node instance reads a role it has no input of");
        assert!(read.contains("no input of the role `less`"), "{read}");
    }
}
