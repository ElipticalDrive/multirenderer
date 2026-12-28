# Node types and references

### Q7 Correctness is tested per node

- Correctness is tested per node, not per structure: each node type has a reference node, and a
  fuzzer or generator compares every component of that type with it (owner, 2026-11-29 and
  2026-11-30).

### Q8 What a node type is

- A node type is a job and its contract: what all its components have in common. The contract holds
  the job in words, the roles its components' inputs and outputs may have, each with its edge type,
  which of them every component requires or gives, the corner cases ([Q15]), and a reference
  covering it ([Q9]). A component says what makes it unique and holds the
  implementation (owner, 2026-12-27). Its functions' facts are no part of the contract: they say how
  and not what (owner, 2026-11-30).
- A role is one specific use of what comes in or goes out, as fine as background against foreground:
  the edge type says what the data is, the role how it is used. The contract gives each role a name,
  a unique value and one edge type, the same in every component; data of another type reaches it
  through an adapter. A component describes each of its inputs and outputs by a role, never by a
  name or a number of its own; a role that does not exist does not compile. Its inputs are a set
  keyed by role, not a list: an edge is connected by the role, and a node's code reads by it
  (architect, 2026-12-27).
- A component may have any number of inputs of one role. They are a set with no order: which of them
  is which makes no difference, and a component reading fewer of them than are connected may read
  any. Where an order decides something, a tie say, a component may go by the order the structure
  gives them if it states that it does; otherwise any of the tied is right ([Q15]) (architect,
  2026-12-27). **◇** The check feeds a component not stating it the same set in another order than
  its reference.
- An input the contract does not require is its component's own: the component takes the role and
  may declare the input optional, meaning that unconnected is no fault; it may as well require it.
  An output not every component gives is its component's own in the same way (owner, 2026-12-27).
  **◇** Where the reference judging the component has none of that role, the component is fed the
  input alone, or its output is compared with nothing, and it is marked as not fully tested there
  ([Q15]). **◇** What is so of inputs and outputs every component has (which are of the same data,
  what an output's data comes from) the contract says, once; where one of them is a component's own,
  the component says it. **◇** A component that does not fit the contract is refused by the
  role's name, and so is a structure leaving an input unconnected that its component needs.
- Node types may overlap: one may be general and contain all of what another does, both existing.
  Neither is redundant, each being a job of its own (architect, 2026-12-27).
- **◇** A role is added to a contract with the first component that uses it, in the type's one
  declaration, by one line; a role no component uses is refused.
- A component can stand in another's place only if its outputs cover the outputs read: a structure
  reading one it lacks is refused by the output's name. Two components using one role match with
  nothing rewired (owner, 2026-12-27). An edge to a role the new component has no input of stands
  unread, never a refusal: the structure, its source and what is saved keep the edge, it costs
  nothing (a node only it reads does not run), and the compiled structure and the editor say that it
  stands unread, as information and not as a fault (owner, 2026-12-24).

### Q9 Every node type has a reference

- Testing uses a set of reference nodes: any number covering the bare contract, any number covering
  particular components; the aim is that what they cover equals or exceeds what needs testing. A
  node type's contract contains a reference covering it, even with no other component. All a
  reference has to do is follow the contract: one made for a component may require an input that is
  not common, and need not behave right with it unconnected (owner, 2026-12-27). A new node type is
  made only for a job that is no existing type's own: no two types are redundant (owner,
  2026-12-23).
- Each node names its reference of choice in its metadata, or none, which says that it is untested.
  It must follow that reference and may deviate everywhere else. The checks act on that statement
  (owner, 2026-12-27). **◇** The reference is of the node's own type and requires no input the node
  lacks; any other is refused, naming both.
- A node type defines a set of metadata present in every node of that type, describing what each one
  is; whether a node is a reference lives there. The node type describes the form of that metadata,
  and each node has its own value of it (owner, 2026-12-01).
- A node type is declared as a library part, in one place: its roles, the edge type of each, which
  of them every component requires or gives, and the form of its nodes' metadata (the fields, each
  with its allowed values). The declaration ensures the correctness of what it declares: **◇** a
  component states its type and names its inputs and outputs by the type's roles; one lacking a
  required input, or giving a role another edge type, or whose metadata does not fit its type's
  form, is refused with a plain message (owner, 2026-12-01).
- What job of its type a node does (an effect, a projection) is what its reference says: the type's
  declaration names the field and lists no values, so a new job arrives with its reference and
  touches no file of the type (owner, 2026-12-04). **◇** Nodes are searched by their job, never
  matched by it.
- The checks know two more duties a node may have besides the reference and one compared with it: a
  generator makes sampled values of an edge type, and a probe turns an output of closures into
  stored values. A type's metadata form says which of its values carry which of these meanings; a
  type may add fields of its own (a subtype, a policy) (owner, 2026-12-01). A source's reference:
  [Q14].
- **◇** A node whose type only its own technique has (a discovery round) is checked the same way:
  its reference is the simplest node of that type, and where one round's choices are the node's own,
  what the rounds leave when run to the end is compared. Corner cases such a reference cannot state
  are covered by the technique's stated policy, and by comparing the component's other
  implementations with its CPU one (the owner left the choice open, 2026-11-30).

### Q10 A reference is trusted through known answers

- A reference node is trusted through hand-checked tiny worlds with known answers (**◇** two at
  least, so that an answer planted in another's place is caught), before anything is scored against
  it (owner, 2026-11-30).
  - **◇** Each decided mode of a corner case its reference declares is covered by a known answer
    too: one worked by hand at that mode, which another mode of the case would fail: one run per
    mode, never per pair of modes.

### Q14 A source's reference

- A source has nothing to be compared with: its reference only probes that its output keeps its
  type's contract (owner, 2026-11-30). The source's node type declares what checks its contract
  (owner, 2026-12-02).
  - It declares them as node types, by the edge types they take (the source's outputs) and give,
    never by a component's name; the references of those types check it. A declared node type that
    takes something else, or of which the library has no reference, is refused with a plain message
    naming the source's type and the edge types. One declaring none has no reference, as any other
    node type without one.
  - A generator of such a type is checked by them like any other source, since what it gives feeds
    every other check.

### Q15 Corner cases

- Corner cases and edge cases are the same thing, and may be the domain of any reference. Whatever
  of a node no reference covers is flagged, so that what has references can be tracked; references
  may be a little behind (owner, 2026-12-01).
- A casting algorithm determines its own corner-case policy (a ray starting on a face shared by two
  cells, a ray starting exactly on a surface, at t = 0, a graze, a tie), and that policy dictates
  how it handles such situations. The reference emulates the policy of the technique it checks, so
  future techniques with other policies are each verified against their own. This is no change of
  architecture (owner, 2026-11-30).
- The definition of a node type describes each corner case that can arise in it, with the list of
  its possible answers and whether it may be left free. It is not fixed for ever: a case is added
  when a technique brings it up. That only known cases are listed is a known limit (owner,
  2026-12-25).
- A technique states which answer it gives to each case, as a property of itself (per API where its
  implementations differ); it may offer a knob to give another. That sets the reference, so that
  both do the same work, and only then is a score fair (owner, 2026-12-25). The reference says which
  cases of its type it covers and by which knob, whose modes are the answers; the check sets those
  knobs to what the technique states and compares. A case a technique does not state is checked
  under the reference's default and scores as measured (proposal accepted by the owner, 2026-12-01).
- **◇** Each case is described in one place: adding one touches the node type, the references
  covering it and the techniques stating it. A case or an answer a component names that its type
  does not describe is refused.
- A case no reference covers refuses no node: the node is marked as not fully tested, the case
  named, wherever its score or its description is shown. A score counts as official only where a
  reference exists that does the same work (owner, 2026-12-25). **◇** One a technique says nothing
  of marks it alike.
- A policy may leave a case free ("any of the tied"): the reference then gives every answer the case
  allows, and a result that is one of them scores equal. The score names the cases left free; a
  technique that wants the case decided pays for it and states the decided mode (proposal accepted
  by the owner, 2026-12-01). The reference gives them by a rank, a knob it declares: with the case
  free it answers, of each element, the one of that rank among the distinct answers allowed. The
  check runs ranks 0, 1, 2, ... until one gives no answer that is new for any element; the union is
  the answers allowed. A reference with a case that can be left free declares its rank and the most
  answers it gives of an element, else it is refused naming its node type; one still giving new
  answers past that many is refused, saying so. It stays a node of the same type, its outputs no
  sets (owner, 2026-12-02).
- The score stays a measurement here as everywhere, never pass or fail (owner, 2026-12-25): a
  technique giving another answer to a case than the one it states fails nothing. It is said beside
  its score, naming the case, as a score worse than its record is.
- How a scatter's combine decides a tie is a fact of the API that implements the combine (the first
  value, or any), stated by the API; a component scattering through it inherits that for the case,
  and the check reads it from the API the component is placed on (proposal accepted by the owner,
  2026-12-01).
