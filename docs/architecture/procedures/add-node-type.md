# Adding a node type

**When.** A job that is no existing type's own. A variant of one that exists is a subtype or a
policy of that type, a field of its metadata. A value no edge type carries needs [the edge
type](add-edge-type.md) too.

**Steps.**

1. `scripts/new_component.py NAME --type TYPE --new --takes ROLE:EDGE.. --gives ROLE:EDGE..` writes
   the type's declaration and NAME, its reference, with two known answers to fill in, each place
   marked; an input with `?` is one only some components have. (`NAME --like nodes/PATTERN` copies
   a type's directory instead.) Of `mr_core::node_type!`, state beside the inputs every component
   requires (`takes`), the outputs every one gives (`gives`) and the roles of the others (`roles`),
   each with its edge type: which inputs an output's data comes from where it has several (`of`) and
   which inputs are of the same data (`same`), of what every component has; its corner cases, and the
   metadata's form:
   `IS_COMPARED` for a type that is checked, `IS_SOURCE` for one that makes what others read.
   - Its name is one no other code says as a string or before `::`: `binding` refuses each place.
   - An edge type no input took before lists a generator from now on ([its page](add-edge-type.md)).
   - An edge type whose values can say one thing in several forms (a state, its boxes cut
     otherwise) has a probe, a component stating `("is", "probe")` and `probes`, giving what is said.
2. Its reference, [a component](add-component.md) stating `("is", "reference")`: the plainest code
   that does the job, on the CPU alone, with two known answers at least, worked by hand and
   expecting different outcomes. A known answer states every input of the reference, `None` for one
   left unconnected; it is run with every feature the reference has, so an input that exists only
   with a feature is given.
3. A technique, if there is one yet: a component of the type naming that reference (`tested`).
4. Code that components of the type share goes in the type's directory, which they alone may name.
5. `scripts/check.py component NAME` for the reference, then for each technique.

**Ends when** `scripts/check.py changed BASE` passes. It runs `component` for each component added,
and `contract`: no input or output unused by every component, no type without a component. No other
part is scored as long as none there was can reach the type: none names it, and it judges none.

**Never.** The core or an unrelated component changed for it: what the core lacks is added to it in
general terms, as a change of its own. A type for a job that is an existing one's own.

**Cost.** `other_out_per` (lines outside its directory that name it, its own components' among them)
and `other_lines_per`; its components as [components](add-component.md).
