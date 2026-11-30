# Check a change with the CLI

Run checks against a running game from the run folder. Each one writes a line to `mangrove.log`.

```
mangrove.exe --where
mangrove.exe --vehicles
```

A quick pass after a build:

| Check | Expect |
|---|---|
| `--where` | a position and `false` on foot or `true` in a vehicle |
| `--vehicles` | the nearby vehicles with names |
| `--preview out.png 1` | the VEHICLES tab drawn into `out.png` |

A second Mangrove process (the menu) can stay open. `HookLock` keeps their requests apart.

Every command is listed in [the CLI reference](../reference/cli.md).
