# How Mangrove gets into the game

Mangrove's menu, loops and hook all run inside the runtime process that runs the title. This page explains
how the code gets there without anything that looks like an attack to an antivirus.

## Why not injection

Loading a DLL into a running process from outside means reserving memory in it, writing the DLL's path there
and starting a thread in it on `LoadLibraryW`. Malware does exactly that, and Windows Defender's behaviour
models remove programs that do it.

## The loader

Windows looks for a DLL the exe imports in the exe's own folder first, unless the DLL is one of the system's
known DLLs. The runtime imports `winmm.dll` (timers) and `xinput1_4.dll` (pads); neither is a known DLL. So a
`winmm.dll` placed next to the runtime's exe is the one that loads.

That `winmm.dll` holds no copy of the system's code. Each of its 181 exports is a forwarder: an entry that
tells the Windows loader "this function is that function in another DLL". The other DLL is named by the path
`\\.\GLOBALROOT\SystemRoot\System32\winmm.dll`, which always reaches the system's own file and never the copy
in the runtime's folder. The forwarders are written as linker directives in a `.drectve` section of the
loader's object file: the linker's command line splits a forwarder at its first dot, which this path has, while
directives in an object file are parsed the way `#pragma comment(linker, ...)` is.

The loader's own code is one thread, started when Windows loads it: it loads `mangrove\mangrove_dll.dll`. If the
file is missing or Windows refuses it, the loader writes `mangrove-loader.txt` beside itself.

## Waiting for the title

The loader runs before the runtime has read the title's exe. Mangrove scans its process for the title's image
(found by its PE time stamp) at most every 2 s until it is there. A large PE image with another time stamp
that Windows did not load is taken as another version of the title, and the menu says so.

## Keys

The runtime reads the keyboard with `GetAsyncKeyState`. Mangrove points the runtime's import of that function at
its own: for a key the menu holds (F4, every key while the menu is open, letters while searching, the numpad
while flying) it answers "up" while the game window is in front; for every other key it asks Windows. Mangrove
reads the real key state every 8 ms and queues presses for the menu, with a repeat for held arrows.

## The command line

The CLI is a developer tool. It does not open the game process: it connects to `\\.\pipe\mangrove-<pid>`, which
the Mangrove in the game serves, sends its arguments, and prints the lines the command logged.
