# continuity

Horizon Rust port of [Continuity](https://github.com/PepperCode1/Continuity)
by PepperCode1 (LGPL-3.0-only). Every upstream Java class maps to one Rust
module with the same names, logic, defaults, and control flow; the Minecraft
client / Fabric renderer surfaces the engine binds sit in `src/seams.rs` with
one seam per upstream call.

## What it carries

- The full properties layer: `BaseCtmProperties` and the Connecting /
  Compact / Random / Repeat / Overlay property families with the exact
  parsing order, defaults, and error paths of the upstream classes.
- The full `CtmLoaderRegistry`: all 25 loader registrations (`ctm`+`glass`,
  `ctm_compact`, `horizontal`/`bookshelf`, `vertical`, the `h+v`/`v+h`
  aliases, `top`, `random`, `repeat`, `fixed`, and the 10 overlay variants)
  with the `createLoader`/`createCustomLoader` helper chain and the two
  built-in resource packs.
- The processor layer: Simple / Compact / Top / StandardOverlay /
  SimpleOverlay quad processors with caching and processing predicates,
  DirectionMaps, QuadUtil, MathUtil, RandomIndexProvider, and the five
  sprite providers.
- The model layer: `CtmBakedModel` + `EmissiveBakedModel` with the
  `ModelWrappingHandler` bake wrap, `ModelObjectsContainer`, and the
  feature states the entity renderer mixins toggle.
- The resource layer: `CtmPropertiesLoader` (pack priority order,
  `java.util.Properties` parsing), `ResourceRedirectHandler`, 
  `CustomBlockLayers` + `EmissiveSuffixLoader` reload listeners, and the
  `BakedModelManagerReloadExtension` with the atlas/sprite loader contexts
  (AtlasLoader/SpriteLoader/BakedModelManager mixins, emissive control,
  stitch carry).
- The config screen, the ModMenu entry, and the falling-block / piston
  entity renderer mixins.

The engine-bound surfaces (block model rendering, atlas json loading, GUI)
sit behind seams; `src/lib.rs` is the native mod entry: it wires the four
config booleans as mod API settings, initializes the core on `client_setup`
exactly as `ContinuityClient.onInitializeClient` does (the CTM loader
registry, the model-wrapping plugin, the custom-block-layers reload
listener), and re-applies the wrap flags from the settings on every
resource reload.

Port: sparticle. Upstream license and credit carried: the crate is
LGPL-3.0-only, copyright (c) PepperCode1. The license text ships with the
source.

## In the game

With **Connected textures** enabled, adjacent blocks of the same glass share a frame. Clear, tinted and stained glass stay separate. Matching pane sides join where their model reaches a shared edge. The mod uses the current block sprites, including texture replacements. It leaves geometry, lighting, tint and shader metadata intact.

The built-in fallback crops joined edges by 1.25 sixteenths of the sprite. Patterns can stretch slightly. It does not draw additional diagonal corner tiles or change pane caps. If a pack supplies OptiFine CTM rules, Horizon handles the entire pack and this fallback stays off. The toggle controls only the fallback.

The four original options appear under Options → Mods. Only **Connected textures** controls this mesh path. Emissive textures, custom block layers and manual culling remain part of the ported core. They do not override Horizon’s pack renderer. The original resource listener and full model-wrapping pipeline still lack a live resource manager.

## Build and verification

Use the Horizon revision in `horizon-mod.toml`. The client adjusts glass before immediate and streamed uploads. Check the pinned update_world fingerprint on engine changes. Run `cargo horizon-mod check` with that SDK and `cargo test --lib` for the core and glass geometry. The launcher’s native build also checks the mixins against the game. The two paths compile separately.
