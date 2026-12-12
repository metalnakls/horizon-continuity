# Continuity

See [README.md](README.md) for behavior, limits and build commands.

- `src/lib.rs` owns the mod settings. The first client tick reads saved values. A changed glass toggle queues one remesh through `src/refresh.rs`.
- `src/mesh.rs` runs on the client before streamed and immediate mesh uploads. It reads neighboring chunks, then uses `src/glass.rs` for atlas selection and UV changes. Keep each vertex paired with its existing shader and lighting data.
- Include both solid and translucent passes in an approved visual test. Check a section boundary, a colored window, panes and a CTM pack. Preserve the existing Continuity core and its license.
