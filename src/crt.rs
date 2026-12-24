//! What the glass of the console shows: the numbers behind `crt.wgsl`.

/// The place of a shock wave in the window, its age from 0 to 1, and its strength.
pub type Wave = [f32; 4];

/// The state of the glass for a frame. Lengths are in logical pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Glass {
    pub time: f32,
    pub scale: f32,
    pub amount: f32,
    pub power: f32,
    pub glitch: f32,
    pub shift: f32,
    pub danger: f32,
    pub focus: f32,
    pub rush: f32,
    pub beat: f32,
    /// Left, top, right and bottom of the map.
    pub map: [f32; 4],
    /// The color of the phosphor, and how much of it.
    pub tint: [f32; 4],
    pub waves: Vec<Wave>,
    pub paused: f32,
    pub cheer: f32,
    /// Where a replay closes in, how far from 0 to 1, and how much it looks like tape.
    pub zoom: [f32; 4],
    /// How thick the casing around the tube is, and how much thicker below it.
    pub casing: [f32; 2],
    /// Its color, and how far you can look into it.
    pub plastic: [f32; 4],
}

impl Glass {
    /// In the order of `Params` in the shader. The first two are the size, which the renderer adds.
    fn params(&self) -> gpui_post::Params {
        let mut params = [0.0; gpui_post::PARAMS];
        params[2..12].copy_from_slice(&[
            self.time,
            self.scale,
            self.amount,
            self.power,
            self.glitch,
            self.shift,
            self.danger,
            self.focus,
            self.rush,
            self.beat,
        ]);
        for (index, side) in self.map.iter().enumerate() {
            params[12 + index] = side * self.scale;
        }
        params[16..20].copy_from_slice(&self.tint);
        for (index, &[x, y, age, strength]) in self.waves.iter().take(6).enumerate() {
            let wave = [x * self.scale, y * self.scale, age, strength];
            params[20 + index * 4..24 + index * 4].copy_from_slice(&wave);
        }
        params[44] = self.paused;
        params[45] = self.cheer;
        params[46] = self.casing[0] * self.scale;
        params[47] = self.casing[1] * self.scale;
        let [x, y, close, tape] = self.zoom;
        params[48..52].copy_from_slice(&[x * self.scale, y * self.scale, close, tape]);
        params[52..56].copy_from_slice(&self.plastic);
        params
    }
}

/// Get the shader ready. Call this before the first window opens.
pub fn install() {
    gpui_post::install(gpui_post::Shader {
        wgsl: include_str!("crt.wgsl"),
        metal: include_str!(concat!(env!("OUT_DIR"), "/crt.metal")),
        hlsl: include_str!(concat!(env!("OUT_DIR"), "/crt.hlsl")),
    });
}

/// Draw the next frames through this glass, or without any.
pub fn show(glass: Option<&Glass>) {
    gpui_post::set(glass.map(Glass::params));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_and_the_map_scale_with_the_screen() {
        let glass = Glass {
            scale: 2.0,
            map: [1.0, 2.0, 3.0, 4.0],
            waves: vec![[10.0, 20.0, 0.5, 1.0]; 9],
            cheer: 0.5,
            zoom: [5.0, 6.0, 1.0, 0.5],
            casing: [7.0, 8.0],
            plastic: [0.1, 0.2, 0.3, 0.4],
            ..Glass::default()
        };
        let params = glass.params();
        assert_eq!(params[12..16], [2.0, 4.0, 6.0, 8.0]);
        assert_eq!(params[48..52], [10.0, 12.0, 1.0, 0.5]);
        assert_eq!(params[52..56], [0.1, 0.2, 0.3, 0.4]);
        assert_eq!(params[40..48], [20.0, 40.0, 0.5, 1.0, 0.0, 0.5, 14.0, 16.0]);
    }
}
