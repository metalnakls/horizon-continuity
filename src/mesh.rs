use super::Game;
use horizon_client::mesher::{OPAQUE_LAYER, SectionMesh, TerrainVertex};
pub(super) type Uploads = Vec<((i32, i32, i32), SectionMesh)>;

pub(super) type Batch = (Uploads, Vec<std::sync::Arc<horizon_client::chunk::Chunk>>);

pub(super) fn join(uploads: &mut Uploads, game: &Game<'_>) {
    if uploads.is_empty()
        || !mod_continuity::connected()
        || game.settings.mods.disabled.contains("continuity")
        || !game.pack.render.connected.is_empty()
    {
        return;
    }
    let render = &game.pack.render;
    let rules = mod_continuity::glass::rules(render.generation, &render.sprite_layers);
    for &mut ((cx, sy, cz), ref mut mesh) in uploads {
        if !mesh.sprite_layers.iter().any(|&layer| rules.matches(layer)) {
            continue;
        }
        let Some(center) = game.world.chunks.get(&(cx, cz)) else {
            continue;
        };
        let base = center.min_y() + sy * 16;
        let at = |[x, y, z]: [i32; 3]| {
            let chunk = game
                .world
                .chunks
                .get(&(cx + x.div_euclid(16), cz + z.div_euclid(16)))?;
            let id = chunk.block(x, base + y, z);
            if game
                .pack
                .context
                .hidden_states
                .get(id.0 as usize)
                .copied()
                .unwrap_or(false)
            {
                return None;
            }
            game.pack
                .assets
                .registry
                .state(id)
                .map(|state| state.name.as_str())
        };
        for list in [&mut mesh.solid, &mut mesh.translucent] {
            for quad in list.as_chunks_mut::<4>().0 {
                let layer = quad[0].layer & !OPAQUE_LAYER;
                if !rules.matches(layer) {
                    continue;
                }
                if let Some(uv) = rules.join_visible(layer, quad.map(|v| v.pos), quad.map(|v| v.uv()), at, mod_continuity::manual_culling()) {
                    for (vertex, uv) in quad.iter_mut().zip(uv) {
                        *vertex = TerrainVertex::new(
                            vertex.pos,
                            uv,
                            vertex.layer,
                            vertex.color,
                            vertex.light,
                        );
                    }
                }
            }
        }
    }
}
