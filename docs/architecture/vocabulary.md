# Vocabulary

One word per thing and no word for two things (owner, 2026-12-21: a concrete vocabulary for every
piece, approved as set). A term's number is its section.

## What a program builds

| Term | No. | Meaning |
|---|---|---|
| **Program** | O18 | Rust code that builds a structure through the library's API (see [The program](program.md)); the system sets it up and runs it (owner, 2026-12-21). Never the compiler's output. |
| **Builder** |  | The API object a program calls to make nodes and edges. |
| **Structure** | O5 | Nodes, edges and knobs: the whole of what a program builds, the description of a renderer. Built by a Rust program only (owner, 2026-12-21; see [The program](program.md)). |
| **Component** |  | A kind of reusable unit: its state, its functions, its typed inputs and outputs, its knobs. Like a struct type. |
| **Node** | O2 | An instance of a component in a structure, like an instance of a struct (what it has and may do: [Nodes](nodes.md)). |
| **Port** |  | A named input or output of a node. |
| **Edge** | O3 | A binding of one node's output port to another's input port, with a timing. |
| **Edge type** | O4 | The contract of what an edge carries (see [Edge types](edge-types.md)). |
| **Role** |  | One specific use of an input or output within a node type; a value of the type's contract (see [References](references.md); owner, 2026-12-27). |
| **Section** | O24 | A piece of a program's structure that runs at its own pace (see [Timing](timing.md); owner, 2026-12-24). *Part* stays for the pieces of a type. |
| **Edge mark** |  | A property of one edge: fuse or apart, iterated, late, async. |
| **Value** |  | One piece of data an edge carries. |
| **Group** | O19 | Values marked as arriving together (see [Timing](timing.md)). |
| **Split, piece** | O22 | A type's own way of dividing a value into pieces, joining pieces back, and running work on pieces (owner, 2026-12-21). |
| **Input node, output node** | O6 | Named nodes marking the boundary between the structure and its caller, which connects each to whatever it chooses. |
| **Opaque node** |  | Rust code the system schedules but does not see into (see [The program](program.md)). |
| **Knob** |  | A setting of a node or an edge from outside it. A *live knob* changes without recompilation; a *build knob* needs it (see [Features](features.md)). |
| **Gate** | O13 | A simulated gap between units, placed on an edge. A gate and a unit are separate concepts: a unit places control, a gate simulates a gap for data; either can exist without the other. |

## What the caller states

| Term | No. | Meaning |
|---|---|---|
| **Caller** |  | Whatever calls the renderer, and is in charge (see [The program](program.md)). |
| **View** |  | The caller's statement of what it wants: camera, image, the colour leaving the renderer, and the features requested. |
| **World** |  | The data rendered, held in world parts (voxels, meshes, lights, materials, textures). |
| **Feature** |  | An optional property of what the renderer is meant to give (lighting, textures, media, transparency, ...), no thing in the code: a node implements it. *Supported*: a node or structure can give it. *Requested*: asked by the view, a build knob (see [Features](features.md)). |
| **Technique** | O7 | A way of rendering or of doing part of it. Often several nodes in a structure; never a unit the system knows. |

## Where it runs

| Term | No. | Meaning |
|---|---|---|
| **Topology** | O20 | The machines and units a program uses (see [Topology and devices](topology.md)). |
| **Machine** |  | One computer of the topology. |
| **Device** | O8 | A slot of the run's device configuration (`cpu`, `gpu`, `gpu1`, ...). Devices are generic (see [Topology and devices](topology.md)). |
| **API** | O9, O10 | The interface by which software speaks to a device's hardware (scalar code, WGSL through wgpu, AVX2, AVX-512). Rasterisation is a technique, not an API: it is a node type or a group of them, whose code uses the hardware rasteriser through an API that reaches it (owner, 2026-11-29); **◇** likewise hardware ray queries. |
| **Back end** | O11 | A pairing of device and API, nothing more; it is not a structure of execution. |
| **Unit** | O21 | A domain of control in the topology: a CPU or a group of CPUs, or a GPU's domain of control (owner, 2026-12-21). |
| **Batch** |  | A buffer of data passed between users: data, never a way of running. |
| **Run of calls** |  | **◇** Consecutive calls on one device engine, driven from its device; its checks are made once at its end. Not a unit of the topology. |
| **Shader** |  | Code run on a GPU. A node walking rays through a data structure is a *walk*. |

## The system

| Term | No. | Meaning |
|---|---|---|
| **System** | O17 | Everything outside the nodes that drives them: **◇** the compiler and what runs its output. |
| **Host** |  | The hard-compiled program of the system on each machine's CPU (see [The program](program.md)). |
| **Compiler** |  | What turns a structure into a compiled program. |
| **Compiled program** |  | The compiler's output. Always named in full, never *program* alone. |
| **Fused region** |  | Nodes compiled together into one piece of code. |
| **Folding** | O23 | The compiler removing everything the current request does not need. **◇** Since 2026-12-22, what lies outside the features switchable at run time (see [Features](features.md)). |
| **Scheduler** |  | The part of the system deciding what runs when and on which unit. |
| **Check** |  | A test of a structure's validity before compilation; a failed check is a refusal. |

## Correctness and people

| Term | No. | Meaning |
|---|---|---|
| **Reference** |  | A guaranteed-correct technique a result is compared with. |
| **Ideal-ness** | O16 | The degree, as a percentage, to which a result matches what a guaranteed-correct reference gives. |
| **Record** |  | Stored results that tests compare against. |

## Retired words

They stand nowhere else in this document.

| Word | No. | Was |
|---|---|---|
| **Frame** | O15 | One output set of data, a new one requested when the previous one finished. No concept of the system (owner, 2026-12-21): nothing is system-wide in timing, and each section runs at its own pace (see [Timing](timing.md)). |
| **Kernel** | O12 | A domain of separate executive control: now a *unit*. Never used for code on a GPU either, which is a *shader*. |
