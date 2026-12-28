# The boundary

### G6 The pipeline meets the rest only at its input and output nodes

- The pipeline meets the rest of the Rust program only at named **input nodes** and **output
  nodes**, which mark its boundary. Whatever uses the renderer (the Rust program around it, the
  worker, a viewer such as the editor) lets the user connect its own functions to them: the render
  coordinates come in from it; a screen output goes wherever it is connected, by default to the
  first display. The renderer is agnostic to where its inputs come from and what its outputs are
  used for; everything beyond the boundary is for whatever uses the renderer to decide (owner,
  2026-11-30).
- Any edge type can be an input or an output of a pipeline: the boundary, of that type, between the
  pipeline and the code outside it on the machine and device where that input or output lies.
  Outside code is treated as a node there, calling and called through the boundary's edge. A send to
  another machine is inside the pipeline.
- Analysis happens inside the pipeline, ahead of the output node (owner, 2026-11-30).
- The renderer only renders (owner, 2026-12-09). The Rust program that uses it talks to it through
  the input nodes and receives its results through the output nodes; an edge that carries both ways,
  as the world's does ([Loading a world in parts](world.md)), carries back through its input node.
  The renderer does no post-processing.
- Camera, time and a world handed in with its changes enter through the boundary, and nothing
  outside reaches a node by another route. A world may also be made inside the pipeline: what makes
  it is an ordinary node, its settings that node's knobs, and it is asked and answers by its edge
  as any world is. A file such a node reads is lent by whoever runs the pipeline, by the name it
  asks for; without it the pipeline is refused, naming the file (the architect, 2026-12-28). A
  pipeline changes neither the world nor the view given: it converts them into another form (owner,
  2026-12-07). A node may give a second view beside the one handed in, of another size with the same
  camera, to render smaller and enlarge afterwards (owner, 2026-12-24).

### G9 Input nodes, output nodes and the view

- An input node is code outside the pipeline handing data in (owner, 2026-12-07): the Rust
  program's way of talking to the renderer, in the pipeline's own representation. Each is typed,
  and its value is set by the caller of the renderer. Compilation may reduce the distinction to a
  much lower-level interface (owner, 2026-11-30). Neither an input node nor an output node is a part
  of the pipeline (owner, 2026-12-08): that it looks like a node from inside is an appearance, kept
  so the pipeline's nodes know nothing of what lies outside. It is the interface between the outside
  and the inside of the renderer, and the compiled output need hold no such detour. **◇** So an
  input node may hold knobs that are no part of the value it hands in: they are read only by the
  code outside the pipeline, and the pipeline never receives them.
- Whether an edge fits the node reading it is checked at compile time, by the edge's features. What
  only the data shows is checked as it enters at an input of the pipeline or arrives from another
  machine, once per value, by light checks the edge type gives; what one node makes for another in
  one machine is not (the architect, 2026-12-27). Each reader decides whether a failure is a warning
  or an error ([L5]), or leaves a check out, its code saying why; one that all leave out is not
  computed. Nothing is inserted to reconcile what is given with what is read.
- An input tells what it holds: its type and the parts of it its readers read. A value is set with
  what it is made of; one of another type or other parts is refused, naming the input, what it holds
  and what was given (owner, 2026-12-02), but a mesh may lack texture coordinates ([F9]).
- The camera data describes everything the renderer needs to know about what it is to render, given
  the world. The lens shift and every other property of the camera itself are part of it and arrive
  at its input node, never as a knob of a node inside the pipeline (owner, 2026-12-01).
- The view carries its camera's motion: the coefficients of a polynomial, as many terms as a
  compile-time knob of the view says. Its edge type owns the code that puts the camera at another
  time; no reader writes its own (architect, 2026-12-28). **◇** The terms count time from the view's
  own moment: the eye's place by its derivatives, the way it looks by turning rates. They lead back
  through the views given before; that clock stands while the camera does.
- A world neither contains nor offers views (owner, 2026-12-07). What restricts a view to what a
  node accepts, or prepares it for the viewer's convenience, is a knob of the view input, work of
  the editor's side, never a node instance of the renderer: the view input describes which view
  inside the world is rendered. The day (hour, latitude, day of the year) describes the world to be
  rendered, so it is a knob of the world input (owner, 2026-12-08), or, of a world made inside, of a
  node of its own between the world's lights and their readers, so that another hour makes neither
  cells nor storage again (as decided by the agent, not by the architect, 2026-12-28); a world's sky
  and lights following it from outside are the editor setting the pipeline's inputs by itself, no
  part of the pipeline.
- The size of a render is a knob of the view, arriving with the view's data at its input node, and
  is agnostic to where the picture is used. Nothing states a display's size: fitting the picture to
  a window or a screen is done by whoever shows it. Changing the size may require a rebuild. The
  core knows only a grid sized by that value (owner, 2026-11-30). **◇** So the core knows no image,
  colour or screen.
- The Rust program outside decides how to show or save what an output gives (owner, 2026-11-30), a
  colour on a display by its own mapping (owner, 2026-12-08).
- An output is handed to its reader as words by default. A reader sharing the device the output
  lives on may ask for it where it lives (the device's buffer, laid out in its type's stored form),
  and then it is not read back; an output nobody asked for is not read (owner, 2026-12-07).

### G19 Formats and transfers

- The view is in charge of the format of the outputs: it requests the format each output is given
  in, and GPU memory shared between processes is one format it can request (owner, 2026-12-22).
- The transfers of inputs and outputs are asynchronous: nobody expects a value to arrive at a given
  time (owner, 2026-12-22).

### G10 What counts as an output

- **◇** What counts as an output: the image, state that affects later images, and whatever the user
  asks to observe. Observing or gating an edge makes it exist; otherwise it may vanish in
  compilation. Timings are measurements, not outputs.

### G34 Colour leaves the renderer in one form

Colour leaves the renderer in one form (owner, 2026-12-07): linear signed fixed point, 1.0 being the
full white of SDR. Values below zero are colours outside the primaries, kept for the mapping to a
display of wider gamut (owner, 2026-12-08). A renderer solving for more accuracy than is asked of it
is slowed down, and a fixed point lets free choices at compile time (smaller numbers) take the rest.
The form is stated by the colour type, so the core still knows no colour: **◇** as the form its
values are written in (see [Edge types](edge-types.md)), so every colour written is in it and no
node makes it so itself.

- The white point (a default of 203 cd/m², BT.2408's reference white, and the user's offset from it)
  is the host's, whose mapping to the display alone reads it. The view carries two knobs for the
  form: the headroom above white, in whole bits (none: SDR; h bits: up to 2^h times white); the
  precision, in bits after the point. The precision is a request, met or
  exceeded, never missed: a node is free to use smaller numbers wherever they still meet it,
  chosen at compile time, so it costs nothing while running.
- The precision is 8 bits after the point unless the user chose otherwise, a floor a carrier may
  exceed (working data holds more); the final rounding to a display's codes is the mapping to the
  display's, not the form's (owner, 2026-12-10).
- The headroom and the precision are knobs of the view needing recompilation (owner, 2026-12-08;
  what that means: [Features](features.md)).
- **◇** The headroom has a largest value, 4 bits (16 times white), the highest code is compiled for:
  a view stating more is refused, naming the knob, when its pipeline is compiled, not clipped to it
  in silence.
- Light becomes the form inside the pipeline, as part of the shading and lighting (owner,
  2026-12-08): the form is the working data wherever it is pertinent, and the common form of the
  colour the pipeline gives out.
- There is one pipeline in a renderer, agnostic to what its outputs go to (owner, 2026-12-08). The
  mapping to a display is done by whatever uses the renderer (its pipeline's code, the worker, a viewer)
  after the pipeline: it applies the display's curve, clips to the headroom the display states and
  rounds to its codes, SDR or HDR (owner, 2026-12-08).
- The mapping to a display only converts to the display's codes and does no tone mapping: a tone
  curve is a post effect, working in the common form of the colour (owner, 2026-12-09). The
  resampling to the view's size stands before it (owner, 2026-12-09).
- That the precision is met is a check, not a hope: a node's declared rounding loss (the
  largest difference it was seen at, in steps of floating point, per device) is held against the
  requested precision by measuring the scored output's difference in the form's own steps
  (2^-precision) at the top of the headroom range: at most half a step (owner, 2026-12-08).
