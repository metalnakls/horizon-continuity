// Keep Horizon in charge of streaming, persistence and upload budgets.
fn streamed(
    mut batch: crate::game::continuity_glass::Batch,
    game: &crate::game::Game<'_>,
) -> crate::game::continuity_glass::Batch {
    crate::game::continuity_glass::join(&mut batch.0, game);
    batch
}
