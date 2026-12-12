fn glass(
    mesh: SectionMesh,
    mesher: &Mesher<'_>,
    region: &[[Option<&Chunk>; 3]; 3],
    sy: i32,
) -> SectionMesh {
    let mut mesh = mesh;
    if mesh.sprite_layers.is_empty()
        || !mod_continuity::connected()
        || !mesher.render.connected.is_empty()
    {
        return mesh;
    }
    let rules = mod_continuity::glass::rules(mesher.render.generation, &mesher.render.sprite_layers);
    if !mesh.sprite_layers.iter().any(|&layer| rules.matches(layer)) {
        return mesh;
    }
    let Some(center) = region[1][1] else { return mesh };
    let base = center.min_y() + sy * 16;
    let at = |[x, y, z]: [i32; 3]| {
        let chunk = region[(1 + z.div_euclid(16)) as usize][(1 + x.div_euclid(16)) as usize]?;
        let id = chunk.block(x, base + y, z);
        if mesher.hidden_states.get(id.0 as usize).copied().unwrap_or(false) {
            return None;
        }
        mesher.assets.registry.state(id).map(|state| state.name.as_str())
    };
    for list in [&mut mesh.solid, &mut mesh.translucent] {
        for quad in list.as_chunks_mut::<4>().0 {
            let layer = quad[0].layer & !OPAQUE_LAYER;
            if !rules.matches(layer) {
                continue;
            }
            if let Some(uv) = rules.join(layer, quad.map(|v| v.pos), quad.map(|v| v.uv()), at) {
                for (vertex, uv) in quad.iter_mut().zip(uv) {
                    *vertex = TerrainVertex::new(vertex.pos, uv, vertex.layer, vertex.color, vertex.light);
                }
            }
        }
    }
    mesh
}
