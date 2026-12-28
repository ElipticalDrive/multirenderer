# Asking and answering

How what an asynchronous edge carries is asked for and handed over. When a section runs for it:
[Timing](timing.md).

### G36 A request and its answer

- All data transferred asynchronously goes by one protocol: the reader calls a request function of
  the source, saying what it wants; the source retrieves that and calls a function of the reader,
  telling it what was received. Over a network it is the same (owner, 2026-12-26).
- A rebuild can be the same thing: a request for much data (owner, 2026-12-26). **◇** What the
  reader holds stays readable until the answer is there, so a second copy exists only of what is
  being replaced, never of the whole for being asynchronous.
- A world is always retrieved asynchronously (owner, 2026-12-26).
- How the answer is handed over is the business of the edge. Normally it is a shared buffer whose
  pointer is handed over; where the edge is serialized it is a blob or a series of blobs (owner,
  2026-12-26). **◇** So it is written once per edge type, as every carrying is ([T11]), and neither
  end knows which it is.
- The source need not know what the reader is doing, and cannot know all that asks of it: the
  reader's function that receives an answer sees to its own correctness. Those that ask need not
  follow the pace of any picture (owner, 2026-12-26). **◇** Both functions are called through the
  edge, so neither end knows the other ([P4]). A node that states no receiving function has the
  common one, which keeps the answer until the node's next run.
- A buffer handed over is written once and read once; or the reader offers a place, in a format it
  states, that the source writes into directly, and nothing is copied (owner, 2026-12-26). **◇** A
  place offered is the source's alone until the answer is given. A buffer for several readers is
  given back once the last has read it.
- There are two kinds of request. An *update* gets one answer. A *subscription* gets one at every
  change, or, by a knob of the receiver, several changes in one batch, which costs less to send and
  arrives later (owner, 2026-12-26). **◇** Its first answer is what holds now, so nothing falls
  between asking and subscribing; it stands until its maker replaces or ends it. An update is the
  same, ended by its answer. So one request of each maker stands on an edge at most: a newer one
  replaces it, answered or not, and what the older already brought is more than wanted ([G35]).
- The edge provides the means of transfer and no strategy: the sender has its own for sending, the
  receiver its own for requesting (owner, 2026-12-26).
- **◇** A reader that says nothing of what it wants subscribes to each next value as it has room
  for it ([G18]). What is wanted of an edge is what its readers ask for together, and everything
  where none of them asks ([G27]); a passive reader ([G30]) takes what that brings.
- Data transferred synchronously is simpler and is routed more directly (owner, 2026-12-26):
  **◇** a ray's steps through a volume are reads in place, no requests.
