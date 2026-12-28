# Control, compilation and speed

### C1 Control lies outside the nodes

- Control lies outside the nodes. **◇** The system decides what is called, when, in what order and
  where results are held.

### C3 Compile-time options

- Any technique that does not significantly affect the deterministic functions of a structure's
  execution (fusion, how code is built, caching, the order of work the system chooses, and the
  like) is taken during compilation as an optional feature that the user can control if they wish
  (owner, 2026-11-29). **◇** Each such option has a default, and turning it off still runs
  every valid structure.

### C4–C10 Fusion

- Fusion is not a back end or an API: it is an input to the compiler, given on the structure and
  shown there (owner, 2026-11-29). An edge may ask to be fused or kept apart; unmarked, the general
  rules decide. A request the rules cannot meet is refused with their reason. The compiled structure
  shows every edge's outcome (compiled into its caller, or stored and why).
- **◇** Fusion rules speak only of properties a node states about itself, so a new node fuses
  without anyone writing code for it. Where no rule applies, the boundary stays.
- **◇** A closure is compiled into its caller. A buffer stands between where the edge joins
  sections, devices or machines, where the structure's edge asks, where either end is a synchronous
  function, and where the reader asks other items than its own.
- An output read by a node that is fused and by one that is not stays fused where it is fused and is
  also written to a buffer for the other reader.
- Whether two nodes are fused may make no difference to the result's speed, because the existing
  compilers optimise across the boundary either way; the program may later also state overrides of
  those compilers' own choices (owner, 2026-11-29; not designed yet).
- Fused and unfused outputs need not be identical bit for bit (a GPU driver, for one, may merge a
  multiply and an add differently once code is merged). No tolerance is fixed: the user controls the
  degree of fusion, and so exactly how things look and work.
- Hand-written fusions may exist, but outside the architecture: everything runs and works properly
  without them. As they accumulate they show how to write a better general fuser, which is known,
  ongoing upkeep.

### C11, C12 Compilers

- Existing compilers (`rustc`, the GPU driver) are used, and no compiler or JIT of our own is
  written, **except** where performance or another rule here makes it necessary.
- **◇** To start, node functions are written in Rust and WGSL and our machinery generates the
  control around them, looking inside functions only when a measured gap demands it.

### C13–C18 Builds

- A node's function exists in one form. A function generic in nothing is compiled with its crate
  and called as it is; every other is built when the pipeline fixes what it is generic in, and the
  pipeline runs once its builds are done.
- A loop several components share is written once, with their type.
- While a changed pipeline is built, the one before the change runs on; the new one takes over
  between two runs when every build is ready. **◇** A failed build is shown: the pipeline before
  the change runs on, and one with none before it does not run.
- Every build is made on the machine it runs on, and cached. The Rust toolchain is a requirement
  of the system, installed with it (`install.py`). A build of native code is loaded into the running
  program, without a restart (owner, 2026-11-29): the core and the parts are themselves shared
  libraries, and the build is linked against those very files.
- A build for the machine uses the machine's own instruction set, as a compile option that is on by
  default. The builds kept on disk have a size limit the user sets (4 GB by default), and a command
  clears them (owner, 2026-11-30). The limit is one for all builds on disk, whichever API keeps
  them; single builds can be deleted by a user who wants more control (owner, 2026-11-30).
- An API whose driver already caches compiled code keeps no cache of the bench's own (owner,
  2026-11-30).

### S1–S7 Speed

- Whatever is compiled and run, fused or not, should be near or equal to the same thing written and
  compiled natively.
- Speed is reached only by general means. Where general rules fall short of a hand-written
  equivalent, the gap is recorded and closed by a better general rule or compiler.
- No cost from composition while running: no runtime flags in hot paths, no wider records or extra
  passes for those who do not use them.
- A pipeline that is slow because of what was asked of it (a poor structure for its algorithm, a
  costly shading model) is accepted as slow.
- **◇** Hand-written equivalents remain the yardstick where they exist. Differences beyond
  measurement noise are logged, explained or not.
- New hand-written versions are not made by default to check speed: an educated estimate (shader
  alone, known costs, existing yardsticks) that lands in the ballpark is enough; one is written only
  when numbers look clearly off and the cause cannot be found otherwise (owner, 2026-11-29).
- Performance data is gathered in the background and nothing waits for it. Its format accepts new
  measures and new methods without invalidating old data.
