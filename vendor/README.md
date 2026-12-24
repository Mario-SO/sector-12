# Patched GPUI renderers

`gpui_platform_apple`, `gpui_renderer_wgpu` and `gpui_renderer_d3d11` are the 0.3.0 crates from
crates.io (Apache-2.0) with one addition: a post-process over the finished frame. Everything added is
in their `src/post.rs`, or marked "Local addition" where it is called. `gpui_post` is new, and holds
what they share with the app.

`gpui` is 0.3.0 without its examples and tests, and with one line changed: `Window::set_scale_factor`
is no longer only for tests. The game uses it to grow with its window.

`[patch.crates-io]` in the root `Cargo.toml` puts them in place. To move to a newer GPUI, copy the new
crates here and add the same lines again.
