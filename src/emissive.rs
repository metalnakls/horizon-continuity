fn emissive(mut render: std::sync::Arc<horizon_client::assets::RenderAssets>)
    -> std::sync::Arc<horizon_client::assets::RenderAssets> {
    // Pack data is still privately owned here. Leave native mod overlays untouched.
    if !mod_continuity::emissive_enabled() && let Some(data) = std::sync::Arc::get_mut(&mut render) {
        data.emissive.clear();
    }
    render
}
