//! Local addition: a post-process over the finished frame, see the `gpui_post` crate.

use anyhow::{Context as _, Result, anyhow};
use gpui_post::{FRAGMENTS, PASSES, Params, SHRINK, Target};
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_foundation::NSString;
use objc2_metal::{
    MTLCommandBuffer, MTLCommandEncoder, MTLDevice, MTLLibrary, MTLLoadAction, MTLPixelFormat,
    MTLPrimitiveType, MTLRenderCommandEncoder, MTLRenderPassDescriptor,
    MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLStorageMode, MTLStoreAction,
    MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
};
use std::{mem, ptr};

type Texture = Retained<ProtocolObject<dyn MTLTexture>>;

struct Targets {
    scene: Texture,
    /// The persistence of this frame and of the last one, which take turns.
    persist: [Texture; 2],
    narrow: [Texture; 2],
    wide: [Texture; 2],
}

pub(crate) struct Post {
    pipelines: Vec<Retained<ProtocolObject<dyn MTLRenderPipelineState>>>,
    targets: Option<Targets>,
    turn: usize,
}

impl Post {
    /// The post-process that the app installed, if it installed one that works.
    pub(crate) fn installed(device: &ProtocolObject<dyn MTLDevice>) -> Option<Self> {
        Self::new(device, gpui_post::installed()?.metal)
            .map_err(gpui_post::failed)
            .ok()
    }

    fn new(device: &ProtocolObject<dyn MTLDevice>, source: &str) -> Result<Self> {
        let library = device
            .newLibraryWithSource_options_error(&NSString::from_str(source), None)
            .map_err(|error| anyhow!("{}", error.localizedDescription()))?;
        let function = |name: &str| {
            library
                .newFunctionWithName(&NSString::from_str(name))
                .with_context(|| format!("finding {name}"))
        };
        let vertex = function("post_vertex")?;
        let pipelines = FRAGMENTS.map(|name| {
            let descriptor = MTLRenderPipelineDescriptor::new();
            descriptor.setVertexFunction(Some(&*vertex));
            descriptor.setFragmentFunction(Some(&*function(name)?));
            // SAFETY: Index zero is within the pipeline's color attachment array.
            let color = unsafe { descriptor.colorAttachments().objectAtIndexedSubscript(0) };
            color.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
            device
                .newRenderPipelineStateWithDescriptor_error(&descriptor)
                .map_err(|error| anyhow!("{name}: {}", error.localizedDescription()))
        });
        Ok(Self {
            pipelines: pipelines.into_iter().collect::<Result<_>>()?,
            targets: None,
            turn: 0,
        })
    }

    /// Where to draw the scene for a frame of this size.
    pub(crate) fn scene(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        width: usize,
        height: usize,
    ) -> Result<Texture> {
        if let Some(targets) = &self.targets
            && (targets.scene.width(), targets.scene.height()) == (width, height)
        {
            return Ok(targets.scene.clone());
        }
        let texture = |shrink: u32| {
            let descriptor = MTLTextureDescriptor::new();
            // SAFETY: The size is positive and no larger than the frame.
            unsafe {
                descriptor.setWidth((width / shrink as usize).max(1));
                descriptor.setHeight((height / shrink as usize).max(1));
            }
            descriptor.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
            descriptor.setUsage(MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead);
            descriptor.setStorageMode(MTLStorageMode::Private);
            device
                .newTextureWithDescriptor(&descriptor)
                .context("allocating a texture for the post-process")
        };
        let targets = self.targets.insert(Targets {
            scene: texture(1)?,
            persist: [texture(1)?, texture(1)?],
            narrow: [texture(SHRINK[0])?, texture(SHRINK[0])?],
            wide: [texture(SHRINK[1])?, texture(SHRINK[1])?],
        });
        Ok(targets.scene.clone())
    }

    /// Draw the scene onto `output` through the shader.
    pub(crate) fn encode(
        &mut self,
        commands: &ProtocolObject<dyn MTLCommandBuffer>,
        output: &ProtocolObject<dyn MTLTexture>,
        params: &Params,
    ) -> Result<()> {
        self.turn = 1 - self.turn;
        let targets = self.targets.as_ref().context("the scene was not drawn")?;
        let texture = |target| -> &ProtocolObject<dyn MTLTexture> {
            match target {
                Target::Scene => &targets.scene,
                Target::Persist => &targets.persist[self.turn],
                Target::LastPersist => &targets.persist[1 - self.turn],
                Target::Narrow(index) => &targets.narrow[index],
                Target::Wide(index) => &targets.wide[index],
                Target::Output => output,
            }
        };
        for pass in PASSES {
            let descriptor = MTLRenderPassDescriptor::new();
            // SAFETY: Index zero is within the render pass's color attachment array.
            let color = unsafe { descriptor.colorAttachments().objectAtIndexedSubscript(0) };
            color.setTexture(Some(texture(pass.to)));
            // Every pass covers its whole target.
            color.setLoadAction(MTLLoadAction::DontCare);
            color.setStoreAction(MTLStoreAction::Store);
            let encoder = commands
                .renderCommandEncoderWithDescriptor(&descriptor)
                .context("creating a pass of the post-process")?;
            encoder.setRenderPipelineState(&self.pipelines[pass.fragment]);
            let along = [pass.along[0], pass.along[1], 0.0, 0.0];
            // SAFETY: The shader reads as many textures and bytes as are bound here, and Metal
            // copies the bytes before the call returns.
            unsafe {
                for (index, from) in pass.from.into_iter().enumerate() {
                    encoder.setFragmentTexture_atIndex(Some(texture(from)), index);
                }
                encoder.setFragmentBytes_length_atIndex(
                    ptr::NonNull::from(params).cast(),
                    mem::size_of_val(params),
                    0,
                );
                encoder.setFragmentBytes_length_atIndex(
                    ptr::NonNull::from(&along).cast(),
                    mem::size_of_val(&along),
                    1,
                );
                encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 3);
            }
            encoder.endEncoding();
        }
        Ok(())
    }
}
