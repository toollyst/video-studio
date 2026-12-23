use kino_gpu::{Gpu, wgpu};

/// A picture that shows at a glance whether drawing works: are the colours right, and does
/// time move?
#[derive(Clone)]
pub struct TestCard {
    pipeline: wgpu::RenderPipeline,
    input: wgpu::Buffer,
    bindings: wgpu::BindGroup,
}

impl TestCard {
    /// Gets everything onto the card. `format` is that of the picture it will be drawn on.
    #[must_use]
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let shader = gpu
            .device
            .create_shader_module(wgpu::include_wgsl!("test_card.wgsl"));
        let pipeline = gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("test card"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("corner"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("point"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            });
        let input = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("test card"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bindings = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("test card"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: input.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            input,
            bindings,
        }
    }

    /// Draws it with the moving line at `line`, from 0 (left) to 1 (right).
    pub fn draw(&self, gpu: &Gpu, view: &wgpu::TextureView, line: f32) {
        let mut bytes = [0; 16];
        bytes[..4].copy_from_slice(&line.to_le_bytes());
        gpu.queue.write_buffer(&self.input, 0, &bytes);

        let mut work = gpu.device.create_command_encoder(&Default::default());
        let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("test card"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: Default::default(),
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bindings, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        gpu.queue.submit([work.finish()]);
    }
}
