# Adding a feature

**When.** A property of the picture that costs more to give, and that a view may want or not. What
changes the picture at no cost, or belongs to one technique, is a [knob](add-knob.md); a post effect
is [a component](add-component.md).

**Steps.**

1. Declare it in `crates/mr-parts/src/featured.rs`, inside `viewed!`: its name, a sentence that also
   says what is shown without it, and the kinds of information it concerns. It is thereby one that
   every view can request; no list is kept beside it.
2. If it needs data, the world gives it: a part of [an edge type](change-a-part.md), or a new one.
3. The reference of each node type that is to support it, then its techniques: a port that exists
   only with it (`only_with`), or a part read only with it (`reads_with`); the component takes it
   from the view (`featured::by_view`), and the code asks for it once (`featured!`, `made_with`). A
   known answer that shows it, worked by hand.
4. `scripts/check.py component NAME` for each: it is scored with the feature on, which adds keys to
   its record.
5. A world that uses it ([a world](add-world.md)), if none does.
6. The output shown in [Features](../../overview/features.md), which lists them.

**Ends when** `scripts/check.py changed BASE` passes: `contract` finds a feature that no component
declares, `references` scores each technique with it.

**Never.** A flag asked while a shader runs, or a check of it in code made without it. A directory
or an object for it.

**Cost.** `other_lines_per` for the declaration; for each component, `in_per` and `keys_per`: one
key more per component and API, never one per combination.
