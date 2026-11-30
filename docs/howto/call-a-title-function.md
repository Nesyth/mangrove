# Call a title function

## A native

1. Find the native's wrapper RVA. It must check its argument count first (`83 79 10 00` within its first
   bytes), or `call_native` refuses it.
2. Try it from the command line (full image address, hex arguments):

   ```
   mangrove.exe --native 0x143c136d0 <args...>
   ```

3. Add a constant in the game crate's module for that area (`pub const SET_ENTITY_COORDS: u64 = 0x3c136d0;`)
   and a function that calls `hook::call_native(g, RVA, &args, result_count)`.
4. Floats travel as their bits (`f32::to_bits`); two floats can share one slot with `hook::pack`.

## A plain function

`hook::call_plain(g, rva, &args)` calls any title function with up to six integer arguments on the script
thread, and returns `rax`.

## Before any call

- Check every pointer argument: read it first and make sure it points where it should. A null module passed
  to a title function ended the game session once.
- A request fails while the pause menu is open: no script runs. Retry once scripts run again.
- Requests that create things need an owner. See [the script hook](../explanation/script-hook.md#why-an-owner).
