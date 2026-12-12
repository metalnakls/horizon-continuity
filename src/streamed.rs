// SPDX-License-Identifier: LGPL-3.0-or-later
// Horizon 8e579d76, horizon-client/src/game/world/world_update.rs.
// The mixin compiler cannot wrap the streaming closure. Preserve the pinned
// implementation and adjust only completed uploads before the budget split.
fn streamed(game: &mut Game<'_>) {
        if let Err(e) = horizon_client::spans::time("poll_remote", || game.poll_remote()) {
            log::warn!("Horizon: {e}");
        }
        if game.export.is_none()
            && let Err(e) = game.advance_studio_replay()
        {
            log::warn!("Horizon Studio replay: {e}");
        }
        // The renderer laid translucent quads out again (a shader pack's flat terrain came
        // or went), or its pages couldn't take the quads' looks it turned on, and dropped every
        // section and far tile: meshed again, as for a new one, with the looks it takes now
        // (`shader_pack_inputs` would otherwise mesh them all again for the looks).
        if game
            .renderer
            .as_mut()
            .is_some_and(Renderer::take_dropped_sections)
        {
            let r = game.renderer.as_ref();
            game.streaming.looks = r.is_some_and(|r| r.terrain_looks());
            game.streaming.ray_looks = r.is_some_and(|r| r.ray_looks());
            game.clear_lod();
            game.all_sections_changed();
        }
        horizon_client::spans::time("prepare_lod", || game.prepare_lod());
        // The columns the single-player server changed in bulk without sending them, which far terrain still drew
        // as this window last saw them: summarized again (taken every tick, far terrain on or off, so none waits).
        if game.remote.is_some() {
            let changed = horizon_client::lan::handoff::take_changed();
            if let Some(lod) = &mut game.lod {
                for chunk in changed {
                    let column = (chunk.x, chunk.z);
                    if game.world.chunks.contains_key(&column) {
                        continue;
                    }
                    lod.observe(&chunk, game.res.facts());
                }
            }
        }
        game.observe_light_edits();
        game.ask_edited_light_emission();
        if let Some(p) = &game.player {
            let own = super::player_chunk(p.position);
            game.streaming.center = game
                .remote
                .as_ref()
                .map_or(own, |r| view_center(own, r.chunk_center));
        }
        horizon_client::spans::time("tick_pregen", || game.tick_pregen());
        // A headless game has nothing to draw sections with: like a server's, they aren't
        // meshed while it has no renderer.
        if game.options.headless {
            game.streaming.mesh = game.renderer.is_some();
        }
        let areas = game.streaming.extra.len();
        let waiting = std::mem::take(&mut game.spawn_wait);
        game.streaming
            .extra
            .extend(waiting.into_iter().map(|chunk| (chunk, 0)));
        game.streaming.upload_backlog = game.pending_uploads.len();
        let plan = horizon_client::spans::time("streaming_plan", || {
            let mut step = game.streaming.begin_plan_update(&mut game.world);
            loop {
                match step {
                    horizon_client::streaming::PlanStep::Ready(plan) => break plan,
                    horizon_client::streaming::PlanStep::Save { chunk, resume } => {
                        game.native_late_full_chunk_snapshot(&chunk);
                        game.streaming.save_finished(chunk);
                        step = game.streaming.resume_plan_update(&mut game.world, resume);
                    }
                }
            }
        });
        let (commit, protos) = game.streaming.prepare_commit(&mut game.world, plan);
        game.native_proto_snapshots(&protos);
        game.streaming.submit_protos(protos);
        let (mut uploads, unloaded) = horizon_client::spans::time("streaming", || {
            game.streaming.complete_commit(&mut game.world, commit)
        });
        crate::game::continuity_glass::join(&mut uploads, game);
        // A render distance shrink releases its memory only once the unloads it causes are over:
        // the smaller view is resident already, so the first update after the change has nothing
        // left to wait for, and the unloads come later (remotely, only when the server sends them).
        if game.release_when_settled && !unloaded.is_empty() {
            game.release_last_unload = Some(Instant::now());
        }
        game.streaming.extra.truncate(areas);
        // Its saved stacks are built against this world's item prototypes as the
        // chunk arrives: the worker that decoded it had no item table.
        game.clean_loaded_stacks();
        // A lectern read from a save resolves its book pages as its chunk
        // arrives (`LecternBlockEntity.loadAdditional`): the chunk was decoded
        // on a worker, which has no game to read a selector or a score with.
        horizon_client::spans::time("resolve_loaded_lecterns", || game.resolve_loaded_lecterns());
        // The viewed levels' meshing, queued after the player's level's (nothing while no view
        // names one).
        if game.streaming.mesh
            && let Some(remote) = &mut game.remote
        {
            let streaming = &game.streaming;
            remote
                .viewed
                .mesh_frame(|| streaming.viewed_mesh_source(), std::time::Instant::now());
        }
        let census = game.collect_chunk_provenance(unloaded.iter().map(|c| (c.x, c.z)));
        let dirty: Vec<_> = unloaded
            .iter()
            .filter(|c| game.world.modified.remove(&(c.x, c.z)))
            .cloned()
            .collect();
        let modified = horizon_client::spans::time("with_entities", || game.with_entities(&dirty));
        game.native_full_chunk_snapshots(&modified);
        let saved: Result<()> = if modified.is_empty() {
            Ok(())
        } else {
            horizon_client::spans::time("save_chunks", || {
                game.save
                    .save_later(&modified, game.pack.assets.registry, world_biomes!(game))?;
                if census.is_some() {
                    game.save.flush()?;
                }
                Ok(())
            })
        };
        if let Err(e) = &saved {
            log::warn!("Horizon: failed to save unloaded chunks: {e}");
        }
        if let Some(census) = census {
            use horizon_core::provenance::{Pass, Place};
            if saved.is_ok() {
                let saved_chunks: std::collections::HashSet<_> =
                    modified.iter().map(|chunk| (chunk.x, chunk.z)).collect();
                for entry in &census {
                    if matches!(entry.0, Place::Chunk { cx, cz, .. } if saved_chunks.contains(&(cx, cz)))
                    {
                        game.publish_provenance_census(Pass::Save, std::slice::from_ref(entry));
                    }
                }
            }
            game.publish_provenance_census(Pass::Unload, &census);
        }
        horizon_client::spans::time("spawn_fresh_chunks", || game.spawn_fresh_chunks());
        game.ask_loaded_light_emission();
        // `ServerLevel.unload`: the saved chunks' block entities go, a jukebox telling the
        // players around it that its song stops.
        if game.remote.is_none() && !unloaded.is_empty() {
            game.server_jukeboxes_unloaded(&unloaded);
        }
        // Vanilla saves the chunk before its unload hook and drops its block entities afterwards.
        horizon_client::spans::time("mods_chunks_changed", || {
            game.native_chunks_loaded();
            game.native_chunks_unloaded(&unloaded);
        });
        for chunk in &unloaded {
            game.world.modified.unloaded(&(chunk.x, chunk.z));
        }
        game.lod_observe_later(uploads.iter().map(|(key, _)| (key.0, key.2)));
        if let Some(lod) = &mut game.lod {
            for chunk in &unloaded {
                game.lod_observe.remove(&(chunk.x, chunk.z));
            }
            // Unloaded columns first (their summaries are all that remains),
            // then resident ones that left the full-detail area (their
            // sections are held until their summary is drawn), then a few
            // other resident ones (the snapshot shares sections, so an edit
            // copies only the touched section). The worker summarizes them.
            horizon_client::spans::time("lod_observe", || {
                for chunk in &unloaded {
                    lod.observe(chunk, game.res.facts());
                }
                let mut remaining =
                    horizon_client::lod::OBSERVE_AHEAD.saturating_sub(lod.observing());
                while remaining > 0 {
                    let asks = lod.take_summary_asks(remaining);
                    if asks.is_empty() {
                        break;
                    }
                    for key in asks {
                        if let Some(chunk) = game.world.chunks.get(&key) {
                            game.lod_observe.remove(&key);
                            lod.observe(chunk, game.res.facts());
                            remaining -= 1;
                        }
                    }
                }
                while lod.observing() < horizon_client::lod::OBSERVE_AHEAD
                    && let Some(&key) = game.lod_observe.iter().next()
                {
                    game.lod_observe.remove(&key);
                    if let Some(chunk) = game.world.chunks.get(&key) {
                        lod.observe(chunk, game.res.facts());
                    }
                }
            });
        }
        horizon_client::spans::time("unload_entities", || game.unload_entities(&unloaded));
        if !unloaded.is_empty() {
            let _span = horizon_client::spans::guard("unload_block_entities");
            let gone_chunks: Vec<(i32, i32)> = unloaded.iter().map(|c| (c.x, c.z)).collect();
            game.world.block_entities.unload_chunks(&gone_chunks);
            if !game.world.block_names.is_empty() {
                let gone: horizon_client::fast_hash::FxHashSet<(i32, i32)> =
                    gone_chunks.iter().copied().collect();
                game.world
                    .block_names
                    .retain(|p, _| !gone.contains(&(p.0 >> 4, p.2 >> 4)));
            }
        }
        // LevelChunk.registerTickContainerInLevel: a chunk that became
        // resident has its tick containers before a command can schedule into
        // it, even in a frozen level that runs no world tick. The unloaded
        // chunks above were saved with their ticks first.
        if game.remote.is_none() {
            horizon_client::spans::time("sync_tick_chunks", || game.sync_tick_chunks());
        }
        let (far_distance, far_reduced) =
            horizon_client::spans::time("far_terrain_choice", || game.far_terrain_choice());
        // Terrain still on its way from the server (single player's integrated one
        // too): the view's outermost columns not all in, or its events not all handled.
        let radius = match &game.remote {
            // As far as the server fills it: its view distance and one.
            Some(r) => game.streaming.radius.min(r.view_distance + 1),
            None => game.streaming.radius,
        };
        let view = (game.streaming.center, radius);
        let has = |column: (i32, i32)| game.world.chunks.contains_key(&column);
        let now = Instant::now();
        let release_due = game.release_settled_now(now);
        let view_arriving = {
            let _span = horizon_client::spans::guard("view_arrival");
            game.view_arrival.arriving(view, now, has)
        };
        game.view_arriving = view_arriving;
        let arriving = view_arriving || game.remote_backlog_delays_frame();
        // Which far tiles a zoom magnifies (`lod::ZoomAim`), read before
        // `game.renderer.as_mut()` below borrows game mutably for the rest of
        // this function. Cheap: trigonometry on one angle, or None when the
        // view is not zoomed.
        let lod_aim = game
            .player
            .as_ref()
            .map(|p| [p.position.x, p.position.y, p.position.z])
            .and_then(|camera| game.lod_aim(camera));
        if let Some(renderer) = game.renderer.as_mut() {
            let g = &game.settings.horizon;
            let budgeted = g.chunk_updates > 0 || g.upload_budget_kib > 0;
            // The meshes, once copied, are freed by a worker (`Streaming::free`).
            if !budgeted && game.pending_uploads.is_empty() && uploads.len() <= AUTO_UPLOADS_AT_ONCE
            {
                horizon_client::spans::time("upload", || {
                    for (key, mesh) in &uploads {
                        renderer.upload(*key, mesh);
                    }
                });
                game.streaming.free(uploads);
            } else {
                // Horizon's chunk-update and upload budgets: the nearest
                // sections go first, the rest wait for later frames; a newer
                // mesh of a waiting section replaces it, and sections of
                // chunks no longer loaded are dropped.
                let pending = &mut game.pending_uploads;
                let chunks = &game.world.chunks;
                let mut spent = Vec::new();
                let centre = game.streaming.center;
                // Section keys count from the world's bottom (`origin`'s min_y + y * 16).
                let bottom = f64::from(game.world.bottom_y());
                let cam_y = game
                    .player
                    .as_ref()
                    .map_or(4, |p| ((p.position.y - bottom) / 16.0).floor() as i32);
                pending.push_batch_for_chunks(uploads, chunks, (centre, cam_y), &mut spent);
                let (limit, budget) = if budgeted {
                    (
                        g.chunk_updates as usize,
                        u64::from(g.upload_budget_kib) * 1024,
                    )
                } else {
                    (0, 0)
                };
                let (mut count, mut bytes) = (0, 0u64);
                // Without the player's budgets, uploads stop once they took this
                // frame's share (`UploadPace::budget`: a quarter of the recent frame
                // time, more with a backlog, at most 2 ms; at least one goes): a burst
                // of finished meshes spreads over frames, nearest first.
                let auto = (!budgeted).then(|| game.upload_pace.budget(pending.len(), arriving));
                let started = Instant::now();
                let upload_span = horizon_client::spans::guard("upload_queue");
                while !pending.is_empty() {
                    if (limit > 0 && count >= limit)
                        || auto.is_some_and(|time| count > 0 && started.elapsed() >= time)
                    {
                        break;
                    }
                    let Some((_, mesh)) = pending.peek_nearest() else {
                        break;
                    };
                    let size = horizon_client::streaming::upload_mesh_bytes(mesh);
                    if budget > 0 && bytes > 0 && bytes + size > budget {
                        break;
                    }
                    let (key, mesh) = pending.pop_nearest().expect("checked above");
                    renderer.upload(key, &mesh);
                    spent.push((key, mesh));
                    count += 1;
                    bytes += size;
                }
                drop(upload_span);
                game.streaming.free(spent);
            }
            renderer.remove_columns(unloaded.iter().map(|c| (c.x, c.z)));
            // Sections whose mesh the arena refused: meshed again, as an edit's section
            // is, once their retry comes due. The mesh is dropped with the uploads above,
            // so this is the only way back for them.
            renderer.queue_upload_retries(&mut game.world.dirty_sections, now);
            // Meshes in the works are the view's terrain while it is new, then edits'.
            let meshing = game.streaming.busy() || !game.pending_uploads.is_empty();
            let sampling = game.lod.as_ref().is_some_and(|lod| lod.sampling());
            renderer.set_terrain_loading(
                arriving || (meshing && game.view_arrival.recent(now)) || sampling,
            );
            // The smaller view a render distance drop asked for has settled:
            // give the peak's memory back once more, now the freed sections
            // and meshes have left every thread's heap (#19332).
            if release_due && !arriving && !meshing && !sampling {
                game.release_when_settled = false;
                game.release_last_unload = None;
                game.streaming.shrink_to_fit();
                game.pending_uploads.shrink_to_fit();
                horizon_threads::release_everywhere();
                log::info!("{}", horizon_threads::release_summary());
            }
            if let (Some(lod), Some(player)) = (&mut game.lod, &game.player) {
                let lod_distance = far_distance.min(horizon_client::lod::MAX_CHUNKS);
                lod.set_near_loading(game.streaming.terrain_loading());
                lod.set_reduced_detail(far_reduced);
                // The covered columns change only with the complete ones and
                // the render area: rebuilt then, not every frame.
                let at = (
                    renderer.lod_detail_revision(),
                    game.streaming.center,
                    game.streaming.radius,
                );
                let covered = (game.lod_covered_at != Some(at)).then(|| {
                    game.lod_covered_at = Some(at);
                    horizon_client::spans::time("lod_covered_set", || {
                        renderer
                            .lod_detail_columns()
                            .filter(|&(x, z)| {
                                horizon_client::streaming::in_view_distance(at.1, at.2, x, z)
                            })
                            .collect()
                    })
                });
                // Far terrain's finest tiles stand where full-detail terrain
                // ends: on a server, where it stops sending chunks, often well
                // inside the render distance. Thousands of chunk-sized tiles
                // between the two filled in long after the coarser ones.
                let detail = game.remote.as_ref().map_or(game.streaming.radius, |r| {
                    game.streaming.radius.min(r.sent_radius())
                });
                let camera = [player.position.x, player.position.y, player.position.z];
                let meshes = horizon_client::spans::time("lod_update", || {
                    lod.update(camera, detail, lod_distance, covered, lod_aim)
                });
                renderer.queue_lods(meshes, lod.removed(), lod.take_cutout());
                // A finished job can hold hundreds of tiles: spread them
                // over frames rather than stall one.
                horizon_client::spans::time("lod_upload", || {
                    renderer.upload_lods(std::time::Duration::from_millis(2))
                });
            }
        }
        // A headless server has no renderer block above: its own view settled
        // after a render-distance drop (`follow_distances`), so shrink its
        // streaming maps and collect its heap, as the window does (#19332).
        if game.renderer.is_none()
            && game.release_settled_now(Instant::now())
            && !game.streaming.busy()
        {
            game.release_when_settled = false;
            game.release_last_unload = None;
            game.streaming.shrink_to_fit();
            horizon_threads::release_everywhere();
            log::info!("{}", horizon_threads::release_summary());
        }
    }
