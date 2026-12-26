# Changing a part others stand on

**When.** The change is to something other parts are scored against or built on: a reference, a node
type, an edge type, a generator, a world, an API, or the code parts share. A component that judges
nothing is changed as it is added, from step 2 of [Adding a component](add-component.md).

**Steps.**

1. Find who stands on it: `git grep -l ' vs NAME (' records/node-scores` for those a reference
   judges; `git grep -wE 'NAME|CamelName'` for those that name it. `scripts/contract.py KIND` says
   what the part has promised them.
2. If what it means changes, the words change first: the section of the constitution as [K1] says,
   the type's sentence, the reference's doc and its known answers, worked by hand again. A known
   answer is never changed to what the code now gives.
3. The part, then each part that stands on it, in the same commit: no old form beside the new one.
4. `scripts/check.py changed BASE` scores what a changed component judges against its records, and
   says each score that fell; it fails for none of them, and writes none. For each that changed by
   intent, `scripts/check.py component N` writes N's record anew. `scripts/check.py records` names
   the records whose keys are others now.
5. The commit says which scores changed, and why.

**Ends when** `scripts/check.py changed BASE` passes with the records committed. Where it picks
`references`, every score is taken.

**Never.** A score that fell and is not said, or a record left as the old reference gave it. A
reference bent to what a technique gives.

**Cost.** `rec_other`: the lines changed in records of parts that were not added.
