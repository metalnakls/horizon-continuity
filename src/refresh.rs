fn refresh(game: &mut Game<'_>) {
    if mod_continuity::take_remesh() && game.player.is_some() {
        game.all_sections_changed();
    }
}
