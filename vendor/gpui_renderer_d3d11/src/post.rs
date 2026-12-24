//! Local addition: a post-process over the finished frame, see the `gpui_post` crate.

use anyhow::{Context, Result, anyhow};
use gpui_post::{FRAGMENTS, PASSES, Params, SHRINK, Target};
use windows::Win32::Graphics::{
    Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, Fxc::D3DCompile, ID3DBlob},
    Direct3D11::{
        D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE,
        D3D11_BUFFER_DESC, D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_FLOAT32_MAX, D3D11_SAMPLER_DESC,
        D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_VIEWPORT,
        ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader, ID3D11RenderTargetView,
        ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
    },
    Dxgi::Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC},
};
use windows::core::{PCSTR, s};

struct Texture {
    texture: ID3D11Texture2D,
    target: ID3D11RenderTargetView,
    view: ID3D11ShaderResourceView,
    width: u32,
    height: u32,
}

impl Texture {
    fn new(device: &ID3D11Device, format: DXGI_FORMAT, width: u32, height: u32) -> Result<Self> {
        let description = D3D11_TEXTURE2D_DESC {
            Width: width.max(1),
            Height: height.max(1),
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let (mut texture, mut target, mut view) = (None, None, None);
        // SAFETY: The description is complete, and every output outlives its call.
        unsafe {
            device.CreateTexture2D(&description, None, Some(&mut texture))?;
            let texture: &ID3D11Texture2D = texture.as_ref().context("no texture")?;
            device.CreateRenderTargetView(texture, None, Some(&mut target))?;
            device.CreateShaderResourceView(texture, None, Some(&mut view))?;
        }
        Ok(Self {
            texture: texture.context("no texture")?,
            target: target.context("no render target")?,
            view: view.context("no view")?,
            width: description.Width,
            height: description.Height,
        })
    }
}

struct Targets {
    scene: Texture,
    /// The persistence of this frame and of the last one, which take turns.
    persist: [Texture; 2],
    narrow: [Texture; 2],
    wide: [Texture; 2],
}

pub(crate) struct Post {
    vertex: ID3D11VertexShader,
    fragments: Vec<ID3D11PixelShader>,
    sampler: Option<ID3D11SamplerState>,
    /// The parameters, and the direction of a pass.
    buffers: [Option<ID3D11Buffer>; 2],
    targets: Option<Targets>,
    turn: usize,
}

impl Post {
    /// The post-process that the app installed, if it installed one that works.
    pub(crate) fn installed(device: &ID3D11Device) -> Option<Self> {
        Self::new(device, gpui_post::installed()?.hlsl)
            .map_err(|error| gpui_post::failed(format!("{error:#}")))
            .ok()
    }

    fn new(device: &ID3D11Device, source: &str) -> Result<Self> {
        let code = compile(source, "post_vertex", s!("vs_5_0"))?;
        let mut vertex = None;
        // SAFETY: The blob holds the compiled shader and outlives the call.
        unsafe { device.CreateVertexShader(bytes(&code), None, Some(&mut vertex))? };
        let fragments = FRAGMENTS.map(|name| {
            let code = compile(source, name, s!("ps_5_0"))?;
            let mut fragment = None;
            // SAFETY: As above.
            unsafe { device.CreatePixelShader(bytes(&code), None, Some(&mut fragment))? };
            fragment.context("no pixel shader")
        });
        let mut sampler = None;
        let description = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            MaxLOD: D3D11_FLOAT32_MAX,
            ..Default::default()
        };
        // SAFETY: The description is complete, and the output outlives the call.
        unsafe { device.CreateSamplerState(&description, Some(&mut sampler))? };
        let buffer = |size: usize| -> Result<Option<ID3D11Buffer>> {
            let description = D3D11_BUFFER_DESC {
                ByteWidth: size as u32,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                ..Default::default()
            };
            let mut buffer = None;
            // SAFETY: As above.
            unsafe { device.CreateBuffer(&description, None, Some(&mut buffer))? };
            Ok(buffer)
        };
        Ok(Self {
            vertex: vertex.context("no vertex shader")?,
            fragments: fragments.into_iter().collect::<Result<_>>()?,
            sampler,
            buffers: [buffer(size_of::<Params>())?, buffer(16)?],
            targets: None,
            turn: 0,
        })
    }

    /// Draw the finished frame in `frame` again, through the shader, onto `output`, its view.
    pub(crate) fn run(
        &mut self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        frame: &ID3D11Texture2D,
        output: &ID3D11RenderTargetView,
    ) -> Result<()> {
        let mut size = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: The output outlives the call.
        unsafe { frame.GetDesc(&mut size) };
        let (width, height) = (size.Width, size.Height);
        let Some(params) = gpui_post::params(width, height) else {
            return Ok(());
        };
        let fits = |it: &Targets| (it.scene.width, it.scene.height) == (width, height);
        if !self.targets.as_ref().is_some_and(fits) {
            let texture =
                |shrink: u32| Texture::new(device, size.Format, width / shrink, height / shrink);
            self.targets = Some(Targets {
                scene: texture(1)?,
                persist: [texture(1)?, texture(1)?],
                narrow: [texture(SHRINK[0])?, texture(SHRINK[0])?],
                wide: [texture(SHRINK[1])?, texture(SHRINK[1])?],
            });
        }
        self.turn = 1 - self.turn;
        let targets = self.targets.as_ref().context("no textures")?;
        let texture = |target| match target {
            Target::Scene | Target::Output => &targets.scene,
            Target::Persist => &targets.persist[self.turn],
            Target::LastPersist => &targets.persist[1 - self.turn],
            Target::Narrow(index) => &targets.narrow[index],
            Target::Wide(index) => &targets.wide[index],
        };
        let [values, direction] = &self.buffers;
        // SAFETY: The buffers are as large as what is copied into them, and every object bound here
        // belongs to `device`.
        unsafe {
            context.OMSetRenderTargets(None, None);
            context.CopyResource(&targets.scene.texture, frame);
            let values = values.as_ref().context("no buffer")?;
            context.UpdateSubresource(values, 0, None, params.as_ptr().cast(), 0, 0);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetShader(&self.vertex, None);
            context.PSSetConstantBuffers(0, Some(&self.buffers));
            context.PSSetSamplers(0, Some(std::slice::from_ref(&self.sampler)));
            context.OMSetBlendState(None, None, 0xFFFF_FFFF);
            context.OMSetDepthStencilState(None, 0);
            for pass in PASSES {
                let to = texture(pass.to);
                let (view, width, height) = match pass.to {
                    Target::Output => (output, width, height),
                    _ => (&to.target, to.width, to.height),
                };
                let along = [pass.along[0], pass.along[1], 0.0, 0.0f32];
                let direction = direction.as_ref().context("no buffer")?;
                context.UpdateSubresource(direction, 0, None, along.as_ptr().cast(), 0, 0);
                // A texture cannot be read and drawn to at once, not even between two passes.
                context.PSSetShaderResources(0, Some(&[None, None, None, None]));
                context.OMSetRenderTargets(Some(&[Some(view.clone())]), None);
                context.RSSetViewports(Some(&[D3D11_VIEWPORT {
                    Width: width as f32,
                    Height: height as f32,
                    MaxDepth: 1.0,
                    ..Default::default()
                }]));
                let views = pass.from.map(|from| Some(texture(from).view.clone()));
                context.PSSetShaderResources(0, Some(&views));
                context.PSSetShader(&self.fragments[pass.fragment], None);
                context.Draw(3, 0);
            }
            context.PSSetShaderResources(0, Some(&[None, None, None, None]));
        }
        Ok(())
    }
}

fn compile(source: &str, entry: &str, profile: PCSTR) -> Result<ID3DBlob> {
    let entry = std::ffi::CString::new(entry)?;
    let (mut code, mut errors) = (None, None);
    // SAFETY: The source is as long as given, and the strings and outputs outlive the call.
    let result = unsafe {
        D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            None,
            None,
            None,
            PCSTR(entry.as_ptr().cast()),
            profile,
            0,
            0,
            &mut code,
            Some(&mut errors),
        )
    };
    if let Err(error) = result {
        let text = errors.map(|it| String::from_utf8_lossy(bytes(&it)).into_owned());
        return Err(anyhow!("{error}: {}", text.unwrap_or_default()));
    }
    code.context("no code")
}

fn bytes(blob: &ID3DBlob) -> &[u8] {
    // SAFETY: A blob holds this many bytes for as long as it lives.
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()) }
}
