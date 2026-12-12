# Continuity

See [README.md](README.md) for behavior, limits and build commands.

- `src/lib.rs` owns the mod settings. The first client tick reads saved values. A changed glass toggle queues one remesh through `src/refresh.rs`.
- `src/mesh.rs` runs on the client before streamed and immediate mesh uploads. It reads neighboring chunks, then uses `src/glass.rs` for atlas selection and UV changes. Keep each vertex paired with its existing shader and lighting data.
- Include both solid and translucent passes in an approved visual test. Check a section boundary, a colored window, panes and a CTM pack. Preserve the existing Continuity core and its license.

## MCR pushes

W authorizes automatic fast-forward pushes after each commit and a sync
check at the end of each turn for this project, including all its mods.
This covers metalnakls-owned public and private repositories and forks.
Verify the outgoing commits and the live destination before pushing, then
verify the remote tip. Use the existing named branch on the owned remote.
If HEAD is detached, the destination is unclear, or earlier unpublished
work lacks approval, keep the commits local and report the blocker.
Never push to third-party upstreams or force-push. Branch creation, tags,
PRs, Pages deployments and releases require separate approval.
