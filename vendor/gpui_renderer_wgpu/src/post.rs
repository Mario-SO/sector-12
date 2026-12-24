//! Local addition: a post-process over the finished frame, see the `gpui_post` crate.

use gpui_post::{FRAGMENTS, PASSES, Params, SHRINK, Target};

struct Targets {
    size: (u32, u32),
    scene: wgpu::TextureView,
    /// The persistence of this frame and of the last one, which take turns.
    persist: [wgpu::TextureView; 2],
    narrow: [wgpu::TextureView; 2],
    wide: [wgpu::TextureView; 2],
}

pub(crate) struct Post {
    format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    pipelines: [wgpu::RenderPipeline; FRAGMENTS.len()],
    sampler: wgpu::Sampler,
    params: wgpu::Buffer,
    /// The direction of each pass, `stride` bytes apart.
    along: wgpu::Buffer,
    stride: u64,
    targets: Option<Targets>,
    turn: usize,
}

const PARAMS_SIZE: u64 = size_of::<Params>() as u64;

impl Post {
    /// The post-process that the app installed, if any.
    pub(crate) fn installed(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Option<Self> {
        let source = gpui_post::installed()?.wgsl;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let texture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                entry(0, uniform),
                entry(1, uniform),
                entry(
                    2,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(3, texture),
                entry(4, texture),
                entry(5, texture),
                entry(6, texture),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipelines = FRAGMENTS.map(|name| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("post_vertex"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(name),
                    targets: &[Some(format.into())],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let buffer = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment);
        let stride = 16u64.next_multiple_of(alignment);
        let along = buffer("post_along", stride * PASSES.len() as u64);
        for (index, pass) in PASSES.iter().enumerate() {
            let direction = [pass.along[0], pass.along[1], 0.0, 0.0f32];
            queue.write_buffer(
                &along,
                stride * index as u64,
                bytemuck::bytes_of(&direction),
            );
        }
        Some(Self {
            format,
            layout,
            pipelines,
            sampler,
            params: buffer("post_params", PARAMS_SIZE),
            along,
            stride,
            targets: None,
            turn: 0,
        })
    }

    /// Where to draw the scene for a frame of this size.
    pub(crate) fn scene(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
    ) -> wgpu::TextureView {
        if let Some(targets) = &self.targets
            && targets.size == (width, height)
        {
            return targets.scene.clone();
        }
        let texture = |shrink: u32| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("post"),
                size: wgpu::Extent3d {
                    width: (width / shrink).max(1),
                    height: (height / shrink).max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        };
        let targets = self.targets.insert(Targets {
            size: (width, height),
            scene: texture(1),
            persist: [texture(1), texture(1)],
            narrow: [texture(SHRINK[0]), texture(SHRINK[0])],
            wide: [texture(SHRINK[1]), texture(SHRINK[1])],
        });
        targets.scene.clone()
    }

    /// Draw the scene onto `output` through the shader.
    pub(crate) fn run(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        output: &wgpu::TextureView,
        params: &Params,
    ) {
        self.turn = 1 - self.turn;
        let Some(targets) = &self.targets else {
            return;
        };
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(params));
        let view = |target| match target {
            Target::Scene => &targets.scene,
            Target::Persist => &targets.persist[self.turn],
            Target::LastPersist => &targets.persist[1 - self.turn],
            Target::Narrow(index) => &targets.narrow[index],
            Target::Wide(index) => &targets.wide[index],
            Target::Output => output,
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("post"),
        });
        for (index, pass) in PASSES.iter().enumerate() {
            let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
            let texture =
                |slot: usize| wgpu::BindingResource::TextureView(view(pass.from[slot]));
            let along = wgpu::BufferBinding {
                buffer: &self.along,
                offset: self.stride * index as u64,
                size: std::num::NonZeroU64::new(16),
            };
            let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post"),
                layout: &self.layout,
                entries: &[
                    entry(0, self.params.as_entire_binding()),
                    entry(1, wgpu::BindingResource::Buffer(along)),
                    entry(2, wgpu::BindingResource::Sampler(&self.sampler)),
                    entry(3, texture(0)),
                    entry(4, texture(1)),
                    entry(5, texture(2)),
                    entry(6, texture(3)),
                ],
            });
            let mut pass_encoder = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: view(pass.to),
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                ..Default::default()
            });
            pass_encoder.set_pipeline(&self.pipelines[pass.fragment]);
            pass_encoder.set_bind_group(0, &bindings, &[]);
            pass_encoder.draw(0..3, 0..1);
        }
        queue.submit(std::iter::once(encoder.finish()));
    }
}
