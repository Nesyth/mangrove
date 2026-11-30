# The script hook

The title's world logic runs in scripts. A script's native call (a script command such as
`SET_ENTITY_COORDS`) jumps from the interpreter into engine code. That code expects the state the
interpreter sets up: the current script instance in TLS, the native context in `rcx`, and the engine
locks the script thread holds. A call made from another thread lacks this state. It either does nothing,
or it hits a lock the thread does not hold and the game freezes.

The hook makes the trainer's calls look like a script's own. The interpreter adds the native table base to
the native's RVA in `r15` and calls it. Mangrove replaces that one instruction with a jump to its stub. The
stub does the add itself and then checks the data block. When a request waits, and the thread, the native
and the script instance match the filters, it claims the request (state 1 → 3). It swaps `r15` for its
trampoline, so the interpreter calls the trampoline with a real native context. The trampoline runs the
request and stores the results (state 2). Then it jumps to the native the script wanted.

## Why a window

A request runs in the call of any native made by one script of the game's script phase: the long-lived
scripts that the game's worker threads take turns running (the player's script 7 first). Until 11-30 it ran
in the window of a plain vector-math native (RVA `0x4d022c0`). Only the pinned helper threads call that
native, each running the same two scripts all the time, and spawns and teleports made there crashed the game
after 1 to 40 actions. The phase scripts are read from the log ring
([hook protocol](../reference/hook-protocol.md#the-script-phase)). When the scripts stop for a moment (the
world loading after a far teleport), the request waits, up to 10 s.

## Why an owner

What a native creates belongs to the script instance that runs it. If that instance ends, the engine later
calls into a dead script, and entering a spawned vehicle crashed the game. The script's vehicle request
(`VEHICLE_REQUEST`) also ties the request to the script whose window runs it: in a phase script's window the
script's own interpreter read an object with a zero header within a second. Mangrove no longer uses it; every
vehicle comes from the engine spawn ([model streaming](model-streaming.md)). The character request stays: it
runs in a long-lived phase script, its result object is rooted for the garbage collector (`0x5171ec0`) while
the ped is made, and the root is dropped once the ped is in the pool. The drop calls `0x2a5c20(table, slot)`
on the root table (`0xabc3b80` + index × `0x30`, four tables) that holds the object in that slot, checked
before and after. A root that is never dropped keeps pointing at the object after the engine frees what it
refers to, and the garbage collector later reads freed memory; a full table (128 slots) ends in an int3.

## Finding the player

With logging on for 1.5 s, every native call lands in the ring. The player's handle is the pair of
arguments passed most often whose second half looks like an entity id (bits 48 to 51 set, 52 to 63 clear).
The same sample gives the scripts of the game's script phase.

## The runtime's TLS

The runtime maps the exe as a DLL with its own TLS index, and rewrites the image's `mov r, gs:[0x58]` into calls
of thunks that add `index × 8`. The stub needs the same offset to read the running script instance. Mangrove
reads it from the thunk behind the title's probe at RVA `0x4f61f00`.
