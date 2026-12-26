# Node types and references

### Q7 Correctness is tested per node

- Correctness is tested per node, not per structure: each node type has a reference node, and a
  fuzzer or generator compares every component of that type with it (owner, 2026-11-29 and
  2026-11-30).

### Q8 What a node type is

- A node type is what a node takes and gives, as a function's signature is: its inputs and outputs,
  each named and of an edge type (owner, 2026-12-24). Its functions' facts are no part of it: they
  say how and not what (owner, 2026-11-30). **◇** Every component of the type uses the type's names,
  so any of them stands in another's place with nothing rewired.
- The type's contract names every input any component of it can have, and says of each which of four
  kinds it is (owner, 2026-12-25): in every component and needed by all; in every component and
  needed by some; in some components and needed by all that have it; in some components and needed
  by some of those. A list input is of one of the four kinds as a whole; it is connected where it
  has a member. Each component states which of these inputs it has and which of them it needs. **◇**
  A component whose statement does not fit the type's is refused by the input's name, and so is a
  structure leaving an input unconnected that its component needs. **◇** An output is named by the
  type in the same way, as given by every component or by some (what a technique hands on to itself,
  say). One given by some is compared with nothing unless a reference of the type gives it, and the
  check says so; a structure reading an output its component lacks is refused by the output's name.
- An input a component does not need adds something used where it is connected and never makes
  another node type; it need not belong to a feature. Where a component lacks an optional input the
  structure connects, the input is not given to it, which is never a refusal, whatever the
  references of the type take. The structure still holds the edge, and so do its source and what is
  saved: another component of the type that has the input, put in its place, reads it again with
  nothing rewired. Meanwhile the edge costs nothing (a node only it reads does not run), and the
  compiled structure and the editor say that it stands unread, as information and not as a fault
  (owner, 2026-12-24).

### Q9 Every node type has a reference

- Every node type gets a reference, trivial ones too: it states the type's contract, symbolically
  and functionally (owner, 2026-11-30). A component whose type differs from every existing one comes
  with that type's reference node. A new node type is made only where no existing one covers the
  job: no two types are redundant (owner, 2026-12-23).
- What a component is within its node type (the type's reference, or one compared with it) is a
  value the component itself states. The checks act on that value, never on the component's name
  (owner, 2026-12-01).
- A node type defines a set of metadata present in every node of that type, describing what each one
  is; whether a node is a reference lives there. The node type describes the form of that metadata,
  and each node has its own value of it (owner, 2026-12-01).
- A node type may have several references, to accommodate different subtypes and policies (owner,
  2026-12-01).
- A node type is declared as a library part, in one place: its named inputs and outputs with their
  edge types, and the form of its nodes' metadata (the fields, each with its allowed values). The
  declaration ensures the correctness of what it declares: **◇** a component states its type and
  takes its ports from it; a component whose code does not fit that type, or whose metadata does not
  fit its type's form, is refused with a plain message (owner, 2026-12-01).
- A field that is a subtype lists no values in the type's declaration: its allowed values are those
  the type's references state, so a new value (an effect, a projection) arrives with its reference
  and touches no file of the type (owner, 2026-12-04).
- The checks know two more duties a node may have besides the reference and one compared with it: a
  generator makes sampled values of an edge type, and a probe turns an open output into stored
  values. A type's metadata form says which of its values carry which of these meanings; a type may
  add fields of its own (a subtype, a policy) (owner, 2026-12-01). A source's reference: [Q14].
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
