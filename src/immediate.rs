fn immediate(
    mut uploads: Uploads,
    game: &crate::game::Game<'_>,
) -> Uploads {
    crate::game::continuity_glass::join(&mut uploads, game);
    uploads
}
