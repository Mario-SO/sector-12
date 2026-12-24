//! What an app and the patched GPUI renderers share: a shader over the finished frame.
//!
//! The app installs the same shader in the language of each renderer, and sets its parameters for
//! every frame. It has one vertex and four fragment entry points:
//!
//! - `post_vertex`: three vertices that cover the target.
//! - `post_persist`: from the scene (texture 0) and the last result of this pass (texture 1).
//! - `post_bright`: from the scene (texture 0), into a quarter of its size.
//! - `post_blur`: from texture 0, along the direction in the second buffer.
//! - `post_composite`: from the scene, the persistence, a narrow and a wide blur (textures 0 to 3).

use std::sync::{Mutex, OnceLock, PoisonError};

/// How many numbers the shader gets. The first two are the size of the frame.
pub const PARAMS: usize = 64;

pub type Params = [f32; PARAMS];

/// The entry points of the fragment stage, in the order of [`Pass`].
pub const FRAGMENTS: [&str; 4] = [
    "post_persist",
    "post_bright",
    "post_blur",
    "post_composite",
];

/// How much smaller the narrow and the wide blur are than the frame.
pub const SHRINK: [u32; 2] = [4, 16];

/// The same shader, once for each renderer.
///
/// In WGSL, group 0 has the parameters (0), the direction (1), a sampler (2), and the textures
/// (3 to 6). In Metal and HLSL each kind counts from 0.
#[derive(Clone, Copy)]
pub struct Shader {
    pub wgsl: &'static str,
    pub metal: &'static str,
    pub hlsl: &'static str,
}

/// The textures that a post-process draws to. The first of each pair is where results end up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Scene,
    /// The persistence of this frame, and of the one before.
    Persist,
    LastPersist,
    Narrow(usize),
    Wide(usize),
    Output,
}

/// One step of the post-process.
#[derive(Clone, Copy, Debug)]
pub struct Pass {
    /// An index into [`FRAGMENTS`].
    pub fragment: usize,
    /// The textures 0 to 3. The ones that a step does not read are the scene.
    pub from: [Target; 4],
    pub to: Target,
    pub along: [f32; 2],
}

const fn pass(fragment: usize, from: [Target; 4], to: Target, along: [f32; 2]) -> Pass {
    Pass {
        fragment,
        from,
        to,
        along,
    }
}

const fn blur(from: Target, to: Target, along: [f32; 2]) -> Pass {
    use Target::Scene;
    pass(2, [from, Scene, Scene, Scene], to, along)
}

/// The steps in order.
pub const PASSES: [Pass; 9] = {
    use Target::*;
    [
        pass(0, [Scene, LastPersist, Scene, Scene], Persist, [0.0, 0.0]),
        pass(1, [Scene, Scene, Scene, Scene], Narrow(0), [0.0, 0.0]),
        blur(Narrow(0), Narrow(1), [1.0, 0.0]),
        blur(Narrow(1), Narrow(0), [0.0, 1.0]),
        blur(Narrow(0), Wide(1), [1.0, 0.0]),
        blur(Wide(1), Wide(0), [0.0, 1.0]),
        blur(Wide(0), Wide(1), [1.0, 0.0]),
        blur(Wide(1), Wide(0), [0.0, 1.0]),
        pass(3, [Scene, Persist, Narrow(0), Wide(0)], Output, [0.0, 0.0]),
    ]
};

static SHADER: OnceLock<Shader> = OnceLock::new();
static VALUES: Mutex<Option<Params>> = Mutex::new(None);

/// Use this shader for every window opened from now on. Only the first call counts.
pub fn install(shader: Shader) {
    SHADER.set(shader).ok();
}

pub fn installed() -> Option<&'static Shader> {
    SHADER.get()
}

/// The parameters of the next frames. `None` draws them without the post-process.
pub fn set(values: Option<Params>) {
    *VALUES.lock().unwrap_or_else(PoisonError::into_inner) = values;
}

/// The parameters for a frame of this size, unless the post-process is off.
pub fn params(width: u32, height: u32) -> Option<Params> {
    let mut values = (*VALUES.lock().unwrap_or_else(PoisonError::into_inner))?;
    (values[0], values[1]) = (width as f32, height as f32);
    Some(values)
}

/// For a renderer whose post-process does not work: say why, once, and draw without it.
pub fn failed(error: impl std::fmt::Display) {
    static SAID: OnceLock<()> = OnceLock::new();
    SAID.get_or_init(|| eprintln!("The screen shader does not work here: {error}"));
}
