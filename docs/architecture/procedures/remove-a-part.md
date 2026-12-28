# Removing a part

**When.** Nothing needs the part: another does all it did, or what it was for is gone. A feature of
the supported set is not removed.

**Steps.**

1. Find what names it: `git grep -wE 'NAME|CamelName'`, docs included; a pipeline names a node
   by its CamelCase value, a record and a test by its name. For a reference also
   `git grep -l ' vs NAME (' records`: its techniques need another reference first.
2. What names it goes over to what replaces it, or goes too. A shipped pipeline or one kept as
   source that existed to show it goes.
3. Remove its directory (a node's: its code and its JSON), and its records (`git rm records/*/NAME.txt`). A node type goes with its
   last node; an edge type with its last reader and its generators; a feature from
   `featured.rs` with its last port; a knob from the node, its reference and the settings that
   set it, the records made anew.
4. If a file under `graphs/` was touched, `multirenderer graphs index`.

**Ends when** `scripts/check.py changed BASE` passes (`contract` finds a record left without its
node, a node type without one, a port no node has), and the search of step 1 finds
nothing.

**Never.** A part left in place unused, or kept under another name. A mention of it as something
that was.

**Cost.** None of its own: `scripts/cost.py` counts what is added. `lib_lines` and `rec_lines` fall.
