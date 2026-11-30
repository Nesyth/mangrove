# Hook protocol

## Placement

| Item | Value |
|---|---|
| Patched site | RVA `0x3de745c`, 7 bytes `4c 03 3d ad a3 ad 05` (`add r15, [rip+X]`, r15 = native RVA) |
| Patch | `e9 <rel32> 66 90` (jump to the stub, two-byte nop) |
| Stub memory | `0x110000` bytes, `PAGE_EXECUTE_READWRITE`, allocated below the image within ±2 GB |
| Code | stub at cave + 0, trampoline at cave + `0x1cb` (`TRAMP`) |
| Data block D | cave + `0x1000` |
| Layout version | `0x56484b3c` at D + `0x3f8` |

Placeholders patched into the stub at install:

| Placeholder | Value |
|---|---|
| `0x1111111111111111` | image + `0x98c1810`, the native base global added to r15 |
| `0x2222222222222222` | D |
| `0x3333333333333333` | image base |
| `0x4444444444444444` | site + 7, the return address |
| `0x5555555555555555` | the trampoline |

## Data block

| Offset | Size | Field |
|---|---|---|
| `+0x000` | u64 | log counter (records written) |
| `+0x008` | u64 | log on (1) |
| `+0x010` | u64 | request state: 0 idle, 1 asked, 3 running, 2 done; the stub claims with `lock cmpxchg` 1 → 3, Mangrove withdraws and clears with compare-and-swap |
| `+0x018` | u64 | function address |
| `+0x020` | u64 | mode: 0 native, 1 plain function |
| `+0x028` | u32 | OS thread filter; Mangrove writes 0 (any thread) |
| `+0x030` | u64 | the original native, saved by the stub |
| `+0x038` | u64 | window filter: the native whose call carries the request; Mangrove writes 0 (any native of the script at `+0x3c0`) |
| `+0x040` | 0x40 | native context: args pointer, results pointer, argc (u32), retc (u32) |
| `+0x080` | 16 × u64 | arguments; a plain call takes the first eight: 1-4 in `rcx`, `rdx`, `r8`, `r9` and the same bits in `xmm0`-`xmm3` (so a float argument works), 5-8 on the stack (stub version `0x56484b3b`) |
| `+0x100` | 8 × u64 | results (`+0x108` holds a plain call's return) |
| `+0x200` | | scratch used by the game crate (handles, descriptors) |
| `+0x300` | 0x20 | the engine spawn functor |
| `+0x340` | 0x40 | the model stream: index (u32), request handle (`+0x348`), zero dword (`+0x350`), 16 zero bytes (`+0x360`) |
| `+0x3c0` | u32 | script instance filter: the script of the game's script phase whose call carries the request |
| `+0x3c8` | u64 | the image's TLS array offset (index × 8) |
| `+0x3d0` | u32 | the instance id to write while the request runs |
| `+0x3d8` | u64 | cleared by the stub before each request |
| `+0x3e0` | u64 | ownerless: 1 runs the request with the running instance id cleared |
| `+0x3e8` | u64 | the follow-up function's return |
| `+0x3f0` | u64 | follow-up function (0 = none), called with result 0 |
| `+0x3f8` | u64 | layout version |
| `+0x1000` | 0x2000 × 128 | the log ring |

## Log record (128 bytes)

| Offset | Field |
|---|---|
| `+0` | native RVA (u32) |
| `+4` | argc (u8) |
| `+8` | OS thread id (u32) |
| `+12` | script instance id (u32) |
| `+16` | 14 × u64 arguments |

## A request

1. Take `HookLock` (`Local\MangroveHook`, a named mutex, waited for without a time limit).
2. Settle the state: 2 → 0; a 1 left by a process that died → 0 (withdrawn); 3 → wait up to 30 s.
3. Pick the windows: the caller's script at `+0x3c0` when it belongs to the script phase, then the phase's
   scripts by call count (up to six). `+0x28` and `+0x38` are set to 0.
4. For each window: write the arguments to `+0x80`, clear the results, write the context to `+0x40`, the
   function to `+0x18`, the mode to `+0x20`, the script to `+0x3c0`, then the state 1 to `+0x10`.
5. Poll `+0x10` every 2 ms. On 2, compare-and-swap it to 0 and read the results. Still 1 after 250 ms:
   compare-and-swap 1 → 0 (if the stub claimed it meanwhile, keep waiting) and try the next window. The
   windows are tried in turn for up to 10 s; a claimed request is waited for up to 30 s.

The trampoline reads the native it continues with (`+0x30`) into `r11` before it writes 2, so a request
sent right after cannot change the native under it (stub version `0x56484b3c`).

## The script phase

The log ring shows two kinds of script threads. About five worker threads take turns running the
long-lived scripts (the player's script 7 and those started with it); each of these scripts is seen on
several threads. About eight other threads each run the same two scripts all the time and call the plain
vector native (`0x4d022c0`) many times a second. Requests made in those pinned scripts' windows crashed the
game in many places after a few spawns or teleports. `find_player` keeps the scripts seen on two threads or
more, or on a thread that runs more than two scripts, sorted by their calls: the script phase. When the list
is empty (right after loading), a request looks again first.

## Natives

A native is called with the context in `rcx`. Every native wrapper starts by checking the argument count
(`83 79 10 00`, `cmp dword [rcx+0x10], 0`) within its first bytes. `call_native` refuses an RVA without it.
