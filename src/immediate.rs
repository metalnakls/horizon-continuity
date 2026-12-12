fn immediate(
    mut uploads: crate::game::continuity_glass::Uploads,
    game: &crate::game::Game<'_>,
) -> crate::game::continuity_glass::Uploads {
    crate::game::continuity_glass::join(&mut uploads, game);
    uploads
}
