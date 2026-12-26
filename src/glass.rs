//! Connected glass without a CTM pack. Preserve quad order, all shader source
//! records and per-vertex shading. Only the sample rectangle changes.
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub struct Rules {
    generation: u64,
    layers: Vec<bool>,
}

static RULES: Mutex<Option<Arc<Rules>>> = Mutex::new(None);

fn glass(name: &str) -> bool {
    matches!(name, "glass" | "tinted_glass") || name.ends_with("_stained_glass")
}

pub fn rules(generation: u64, sprites: &BTreeMap<String, u32>) -> Arc<Rules> {
    let mut cached = RULES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(rules) = &*cached && rules.generation == generation {
        return Arc::clone(rules);
    }
    let mut layers = Vec::new();
    for (name, &layer) in sprites {
        if let Some(name) = name.strip_prefix("minecraft:block/").or_else(|| name.strip_prefix("block/"))
            && glass(name)
        {
            let index = layer as usize;
            if index >= layers.len() {
                layers.resize(index + 1, false);
            }
            layers[index] = true;
        }
    }
    let rules = Arc::new(Rules { generation, layers });
    *cached = Some(Arc::clone(&rules));
    rules
}

impl Rules {
    pub fn matches(&self, layer: u16) -> bool {
        self.layers.get(layer as usize).copied().unwrap_or(false)
    }

    pub fn join<'a>(
        &self, layer:u16, pos:[[f32;3];4], uv:[[f32;2];4],
        at:impl Fn([i32;3])->Option<&'a str>
    )->Option<[[f32;2];4]> { self.join_visible(layer,pos,uv,at,false) }

    pub fn join_visible<'a>(
        &self,
        layer: u16,
        pos: [[f32; 3]; 4],
        mut uv: [[f32; 2]; 4],
        at: impl Fn([i32; 3]) -> Option<&'a str>,
        manual: bool,
    ) -> Option<[[f32; 2]; 4]> {
        if !self.matches(layer) {
            return None;
        }
        let edge = |i: usize| [0, 1, 2].map(|k| pos[i][k] - pos[0][k]);
        let [a, b, c] = edge(1);
        let [d, e, f] = edge(3);
        let normal = [b*f - c*e, c*d - a*f, a*e - b*d];
        let axis = normal.iter().position(|v| v.abs() > 0.0001)?;
        if !pos.iter().all(|p| p[axis] == pos[0][axis]) {
            return None;
        }
        // Move inside the face before flooring, including on positive section boundaries.
        let cell = [0, 1, 2].map(|k| {
            let mean = pos.iter().map(|p| p[k]).sum::<f32>() * 0.25;
            (mean - normal[k] * 0.001).floor() as i32
        });
        if !cell.iter().all(|v| (0..16).contains(v)) {
            return None;
        }
        let name = at(cell)?;
        let block = name.strip_prefix("minecraft:")?;
        if !glass(block.strip_suffix("_pane").unwrap_or(block)) {
            return None;
        }
        // Avoid processing an internal face between matching full blocks.
        let full = !block.ends_with("_pane");
        let hidden = full && {
            let mut other = cell;
            other[axis] += normal[axis].signum() as i32;
            at(other) == Some(name)
        };
        if manual && hidden { return None; }
        // Find UV edges by the actual vertex order, so mirrored, rotated and
        // partial pane faces join on the correct side. Leave the outer frame.
        let mut changed = false;
        for i in 0..4 {
            let j = (i + 1) % 4;
            for k in 0..3 {
                if k == axis || pos[i][k] != pos[j][k] {
                    continue;
                }
                let delta = match pos[i][k] - cell[k] as f32 {
                    0.0 => -1,
                    1.0 => 1,
                    _ => continue,
                };
                let mut next = cell;
                next[k] += delta;
                if at(next) != Some(name) {
                    continue;
                }
                // A step or inside corner hides the neighbouring face. The
                // visible surface ends here even though the blocks touch.
                if full && !hidden {
                    let mut front = next;
                    front[axis] += normal[axis].signum() as i32;
                    if at(front) == Some(name) {
                        continue;
                    }
                }
                for t in 0..2 {
                    if uv[i][t] != uv[j][t] {
                        continue;
                    }
                    // One frame texel plus an inset against linear filtering.
                    const INSET: f32 = 1.25 / 16.0;
                    let sample = match uv[i][t] {
                        0.0 => INSET,
                        1.0 => 1.0 - INSET,
                        _ => continue,
                    };
                    uv[i][t] = sample;
                    uv[j][t] = sample;
                    changed = true;
                }
            }
        }
        changed.then_some(uv)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOUTH: [[f32; 3]; 4] = [
        [15., 1., 1.], [15., 0., 1.], [16., 0., 1.], [16., 1., 1.],
    ];
    const UV: [[f32; 2]; 4] = [[0., 0.], [0., 1.], [1., 1.], [1., 0.]];

    fn atlas() -> Arc<Rules> {
        rules(1, &BTreeMap::from([
            ("minecraft:block/glass".into(), 5),
            ("minecraft:block/red_stained_glass".into(), 6),
            ("minecraft:block/stone".into(), 7),
        ]))
    }

    #[test]
    fn only_the_shared_edge_is_removed_across_a_section_boundary() {
        let at = |p: [i32; 3]| matches!(p, [15..=16, 0, 0]).then_some("minecraft:glass");
        let uv = atlas().join(5, SOUTH, UV, at).unwrap();
        assert_eq!(uv, [[0., 0.], [0., 1.], [0.921875, 1.], [0.921875, 0.]]);
        assert!(atlas().join(7, SOUTH, UV, at).is_none());
    }

    #[test]
    fn inside_corner_keeps_the_exposed_frame_across_sections() {
        let at = |p: [i32; 3]| matches!(p, [15, 0, 0] | [16, 0, 0..=1]).then_some("minecraft:glass");
        assert!(atlas().join(5, SOUTH, UV, at).is_none());
    }

    #[test]
    fn mirrored_pane_keeps_its_outer_half() {
        let pane = SOUTH.map(|[x, y, _]| [x.max(15.5), y, 0.5625]);
        let at = |p: [i32; 3]| matches!(p, [15..=16, 0, 0]).then_some("minecraft:red_stained_glass_pane");
        let mirrored = UV.map(|[u, v]| [(1. - u) / 2., v]);
        let uv = atlas().join(6, pane, mirrored, at).unwrap();
        assert_eq!(uv, [[0.5, 0.], [0.5, 1.], [0.078125, 1.], [0.078125, 0.]]);
    }

    #[test]
    fn tinted_and_stained_glass_never_join_other_materials() {
        for other in ["minecraft:blue_stained_glass", "minecraft:tinted_glass", "minecraft:stone"] {
            let at = |p| Some(if p == [15, 0, 0] { "minecraft:red_stained_glass" } else { other });
            assert!(atlas().join(6, SOUTH, UV, at).is_none());
        }
    }

    #[test]
    fn all_six_face_directions_find_the_same_source_block() {
        for axes in [[0, 1, 2], [1, 2, 0], [2, 0, 1]] {
            for sign in [1., -1.] {
                let face = SOUTH.map(|[x, y, _]| {
                    let p = [x - 15., y, if sign > 0. { 1. } else { 0. }];
                    axes.map(|axis| p[axis])
                });
                let face = if sign < 0. { [face[3], face[2], face[1], face[0]] } else { face };
                let at = |p| {
                    let [x, y, z]: [i32; 3] = p;
                    (x.abs() + y.abs() + z.abs() <= 1).then_some("minecraft:glass")
                };
                let uv = atlas().join(5, face, UV, at).unwrap();
                assert_eq!(uv, [[0.078125, 0.078125], [0.078125, 0.921875],
                    [0.921875, 0.921875], [0.921875, 0.078125]]);
            }
        }
    }

    #[test]
    fn manual_check_skips_hidden_faces_only() {
        let hidden = |_: [i32;3]| Some("minecraft:glass");
        assert!(atlas().join_visible(5,SOUTH,UV,hidden,true).is_none());
        assert!(atlas().join_visible(5,SOUTH,UV,hidden,false).is_some());
        let visible = |p:[i32;3]| (p[2]==0).then_some("minecraft:glass");
        assert!(atlas().join_visible(5,SOUTH,UV,visible,true).is_some());
    }

    #[test]
    fn reload_reassigns_sprite_layers() {
        assert!(atlas().matches(5));
        let next = rules(2, &BTreeMap::from([("minecraft:block/glass".into(), 9)]));
        assert!(!next.matches(5));
        assert!(next.matches(9));
    }
}
