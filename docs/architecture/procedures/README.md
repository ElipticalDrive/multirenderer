# Procedures

How a thing is added, changed or removed: a page for each action, whose steps alone are enough to do
it. Each has the same parts: when it applies; its steps; the check that ends it; what is never done;
what its cost is measured by. What the thing must keep is said by its contract
(`scripts/contract.py KIND`), and why by the sections that cites; neither is repeated here.

`scripts/check.py changed BASE` ends every one: from the paths changed since the commit BASE, where
the work began, it picks the checks, the test files holding the contract of each kind of part
touched among them. Where an action has a check beside it, its page says so.

| Page | For |
|---|---|
| [Adding a component](add-component.md) | a technique of a node type that exists; a reference |
| [Adding a node type](add-node-type.md) | a job no node type covers |
| [Adding an edge type](add-edge-type.md) | a value no edge type carries |
| [Adding an API](add-api.md) | a language or library that components have code for |
| [Adding a world](add-world.md) | a scene the program feeds a renderer |
| [Adding a feature](add-feature.md) | a property of the picture that a view can ask for |
| [Adding a knob](add-knob.md) | a number a person or a program may set |
| [Adding a program](add-program.md) | a shipped renderer; a graph kept as source |
| [Changing a part others stand on](change-a-part.md) | a reference, a type, a generator, shared code |
| [Making it faster](make-faster.md) | a part or shared code, what it gives staying as it is |
| [Removing a part](remove-a-part.md) | any of the above |

A rule is changed as [Keeping to this document](../keeping-to-this-document.md) says.

What an action costs is measured by `scripts/cost.py`; each page names the columns. A cost that grew
is said as a warning. **◇** The pages are the agent's; a step found missing or wrong is mended here
in the commit that found it.
