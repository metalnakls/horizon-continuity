// Keep Horizon in charge of streaming, persistence and upload budgets.
fn streamed(
    mut batch: (Uploads, Vec<Arc<horizon_client::chunk::Chunk>>),
    game: &crate::game::Game<'_>,
) -> (Uploads, Vec<Arc<horizon_client::chunk::Chunk>>) {
    crate::game::continuity_glass::join(&mut batch.0, game);
    batch
}
