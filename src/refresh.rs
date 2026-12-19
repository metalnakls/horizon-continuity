fn refresh(game: &mut Game<'_>) {
    if !game.on("continuity") { return; }
    if mod_continuity::take_reload() { game.reload_packs(); }
    let desired = if mod_continuity::custom_layers_enabled() {
        game.pack_ids.as_ref().map(|ids| ids.layers.clone()).unwrap_or_default()
    } else {
        Default::default()
    };
    let changed = game.streaming.block_layers != desired;
    if changed { game.streaming.block_layers = desired; }
    if game.player.is_some() && (mod_continuity::take_remesh() || changed) {
        game.all_sections_changed();
    }
}
