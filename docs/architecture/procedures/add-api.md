# Adding an API

**When.** A language or library that components are to have code for (another shading language,
another way to a device). A device of an API that exists is found by that API, and needs nothing
added.

**Steps.**

1. Write `crates/mr-parts/apis/NAME/mod.rs` by hand: `api()` states its facts (`ApiFacts`: whether
   its code is native, a shader, can allocate, is built together), the device slots it reaches
   (`host` is said by the one native API the system itself runs in, and by no other), how it is
   opened, what it keeps built, how it combines a scatter, and the code of each form a type states
   that its components write (`forms`; a native one needs all of them); `painting()` how it shows a
   picture in a window, `None` where it does not. `tests/fixtures/apis/probe_api` is the smallest
   there is.
2. Its back end (`mr_core::Backend`), with every call's end reported and its failures said in words.
3. Edge types gain a declaration for it, each in its own directory, where a component first needs
   one: the element's type (`ApiType`) and the type's functions.
4. Components gain code for it one by one (`code`, and the API in each function's `apis`); each is
   then checked by `scripts/check.py component NAME` on the API too.

**Ends when** `scripts/check.py changed BASE` passes, `multirenderer parts` lists it, and a
component with code for it is scored on it: an API that nothing has code for is checked by nothing
but its facts.

**Never.** The API named by the core, or by a node type. A component made to need it.

**Cost.** `other_lines_per` for the API; for the components that gain code, `in_per`.
