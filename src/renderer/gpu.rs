use crate::error::{Error, Result};
use crate::models::{UvAngle, UvFace, UvMirror, UvOffset, Vector3};
use crate::renderer::config::{RenderConfig, TintConfig};
use crate::renderer::debug::RenderFace;
use crate::texture::{transform_uv_coords, Texture, TintGradient};
use bytemuck::{Pod, Zeroable};
use image::RgbaImage;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, OnceLock};
use wgpu::util::DeviceExt;

const GRADIENT_WIDTH: u32 = 256;
const DEPTH_BIAS: f32 = 0.001;
const BILINEAR_EPSILON: f32 = 0.001;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuVertex {
    position: [f32; 3],
    uv: [f32; 2],
    tint_index: u32,
    normal: [f32; 3],
}

const GPU_VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Float32x2,
    2 => Uint32,
    3 => Float32x3
];

impl GpuVertex {
    fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &GPU_VERTEX_ATTRIBUTES,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DownscaleVertex {
    position: [f32; 2],
    uv: [f32; 2],
}

const DOWNSCALE_VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2];

impl DownscaleVertex {
    fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<DownscaleVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &DOWNSCALE_VERTEX_ATTRIBUTES,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ShaderConfig {
    texture_width: f32,
    texture_height: f32,
    bilinear: u32,
    lighting_enabled: u32,
    light_dir: [f32; 3],
    _pad0: f32,
    ambient: f32,
    diffuse: f32,
    _pad1: [f32; 2],
}

struct CachedTexture {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    width: u32,
    height: u32,
}

struct GradientCache {
    hash: u64,
    rows: u32,
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
}

struct RenderCache {
    width: u32,
    height: u32,
    render_texture: wgpu::Texture,
    render_view: wgpu::TextureView,
    _depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
}

struct ReadbackCache {
    width: u32,
    height: u32,
    output_texture: Option<wgpu::Texture>,
    output_view: Option<wgpu::TextureView>,
    output_buffer: wgpu::Buffer,
    padded_bytes_per_row: u32,
}

struct GpuRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    gradient_cache: Option<GradientCache>,
    render_cache: Option<RenderCache>,
    readback_cache: Option<ReadbackCache>,
    texture_cache: HashMap<usize, CachedTexture>,
    downscale_pipeline: DownscalePipeline,
}

struct DownscalePipeline {
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    vertex_buffer: wgpu::Buffer,
    vertex_count: u32,
}

struct TextureBatch<'a> {
    texture: &'a Texture,
    vertices: Vec<GpuVertex>,
}

struct GpuBatch {
    vertex_buffer: wgpu::Buffer,
    vertex_count: u32,
    bind_group: wgpu::BindGroup,
    _uniform_buffer: wgpu::Buffer,
}

impl GpuRenderer {
    fn new() -> Result<Self> {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .ok_or_else(|| Error::Parse("No compatible GPU adapter found".to_string()))?;

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("gpu-renderer-device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
            },
            None,
        ))
        .map_err(|e| Error::Parse(format!("Failed to create GPU device: {}", e)))?;

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gpu-renderer-shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER_SOURCE.into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gpu-renderer-bind-layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("gpu-renderer-pipeline-layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("gpu-renderer-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                buffers: &[GpuVertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });

        let downscale_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gpu-downscale-shader"),
            source: wgpu::ShaderSource::Wgsl(DOWNSCALE_SHADER.into()),
        });

        let downscale_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("gpu-downscale-bind-layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            multisampled: false,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let downscale_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("gpu-downscale-pipeline-layout"),
                bind_group_layouts: &[&downscale_bind_group_layout],
                push_constant_ranges: &[],
            });

        let downscale_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("gpu-downscale-pipeline"),
            layout: Some(&downscale_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &downscale_shader,
                entry_point: "vs_main",
                buffers: &[DownscaleVertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &downscale_shader,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });

        let downscale_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("gpu-downscale-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let downscale_vertices = [
            DownscaleVertex {
                position: [-1.0, -1.0],
                uv: [0.0, 1.0],
            },
            DownscaleVertex {
                position: [1.0, -1.0],
                uv: [1.0, 1.0],
            },
            DownscaleVertex {
                position: [-1.0, 1.0],
                uv: [0.0, 0.0],
            },
            DownscaleVertex {
                position: [-1.0, 1.0],
                uv: [0.0, 0.0],
            },
            DownscaleVertex {
                position: [1.0, -1.0],
                uv: [1.0, 1.0],
            },
            DownscaleVertex {
                position: [1.0, 1.0],
                uv: [1.0, 0.0],
            },
        ];
        let downscale_vertex_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("gpu-downscale-vertex-buffer"),
                contents: bytemuck::cast_slice(&downscale_vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });

        Ok(Self {
            device,
            queue,
            pipeline,
            bind_group_layout,
            gradient_cache: None,
            render_cache: None,
            readback_cache: None,
            texture_cache: HashMap::new(),
            downscale_pipeline: DownscalePipeline {
                pipeline: downscale_pipeline,
                bind_group_layout: downscale_bind_group_layout,
                sampler: downscale_sampler,
                vertex_buffer: downscale_vertex_buffer,
                vertex_count: downscale_vertices.len() as u32,
            },
        })
    }

    fn ensure_gradient(&mut self, gradient_data: &[u8], rows: u32) -> Result<()> {
        let rows = rows.max(1);
        let hash = hash_gradient_data(gradient_data, rows);
        if let Some(cache) = &self.gradient_cache {
            if cache.hash == hash && cache.rows == rows {
                return Ok(());
            }
        }

        let texture = upload_texture(
            &self.device,
            &self.queue,
            "tint-gradient",
            GRADIENT_WIDTH,
            rows,
            gradient_data,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.gradient_cache = Some(GradientCache {
            hash,
            rows,
            _texture: texture,
            view,
        });
        Ok(())
    }

    fn ensure_texture(&mut self, texture: &Texture) -> Result<usize> {
        let key = texture as *const Texture as usize;
        let (width, height) = texture.dimensions();
        let needs_upload = match self.texture_cache.get(&key) {
            Some(cache) => cache.width != width || cache.height != height,
            None => true,
        };

        if needs_upload {
            let texture_image = texture.to_rgba8();
            let texture_data = texture_image.into_raw();
            let gpu_texture = upload_texture(
                &self.device,
                &self.queue,
                "gpu-renderer-texture",
                width,
                height,
                &texture_data,
            );
            let view = gpu_texture.create_view(&wgpu::TextureViewDescriptor::default());
            self.texture_cache.insert(
                key,
                CachedTexture {
                    _texture: gpu_texture,
                    view,
                    width,
                    height,
                },
            );
        }
        Ok(key)
    }

    fn ensure_render_cache(&mut self, width: u32, height: u32) -> Result<()> {
        let width = width.max(1);
        let height = height.max(1);
        let needs_rebuild = match self.render_cache.as_ref() {
            Some(cache) => cache.width != width || cache.height != height,
            None => true,
        };

        if needs_rebuild {
            let render_texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("gpu-renderer-render"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let render_view = render_texture.create_view(&wgpu::TextureViewDescriptor::default());

            let depth_texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("gpu-renderer-depth"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let depth_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());

            self.render_cache = Some(RenderCache {
                width,
                height,
                render_texture,
                render_view,
                _depth_texture: depth_texture,
                depth_view,
            });
        }
        Ok(())
    }

    fn ensure_readback_cache(
        &mut self,
        width: u32,
        height: u32,
        needs_output_texture: bool,
    ) -> Result<()> {
        let width = width.max(1);
        let height = height.max(1);
        let needs_rebuild = match self.readback_cache.as_ref() {
            Some(cache) => {
                cache.width != width
                    || cache.height != height
                    || cache.output_texture.is_some() != needs_output_texture
            }
            None => true,
        };

        if needs_rebuild {
            let output_texture = if needs_output_texture {
                let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("gpu-renderer-output"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
                Some(texture)
            } else {
                None
            };
            let output_view = output_texture
                .as_ref()
                .map(|texture| texture.create_view(&wgpu::TextureViewDescriptor::default()));

            let (output_buffer, padded_bytes_per_row) =
                create_output_buffer(&self.device, width, height);

            self.readback_cache = Some(ReadbackCache {
                width,
                height,
                output_texture,
                output_view,
                output_buffer,
                padded_bytes_per_row,
            });
        }
        Ok(())
    }
}

fn gpu_renderer() -> Result<std::sync::MutexGuard<'static, GpuRenderer>> {
    static GPU_RENDERER: OnceLock<Mutex<GpuRenderer>> = OnceLock::new();
    if GPU_RENDERER.get().is_none() {
        let renderer = GpuRenderer::new()?;
        let _ = GPU_RENDERER.set(Mutex::new(renderer));
    }
    let renderer = GPU_RENDERER
        .get()
        .ok_or_else(|| Error::Parse("GPU renderer initialization failed".to_string()))?;
    renderer
        .lock()
        .map_err(|_| Error::Parse("GPU renderer lock poisoned".to_string()))
}

pub(crate) fn render_scene_gpu(
    render_faces: &[RenderFace],
    texture: &Texture,
    output_width: u32,
    output_height: u32,
    tint_config: Option<&TintConfig>,
    config: RenderConfig,
    depth_range: (f32, f32),
) -> Result<RgbaImage> {
    if render_faces.is_empty() {
        return Ok(RgbaImage::new(output_width, output_height));
    }

    let mut gradients: Vec<TintGradient> = Vec::new();
    let mut gradient_indices: HashMap<usize, u32> = HashMap::new();
    let mut texture_batches: Vec<TextureBatch> = Vec::new();
    let mut texture_indices: HashMap<usize, usize> = HashMap::new();

    let (near, far) = sanitize_depth_range(depth_range);
    let depth_span = (far - near).max(0.0001);
    let half_width = (output_width.max(1) as f32) * 0.5;
    let half_height = (output_height.max(1) as f32) * 0.5;

    let default_uv_face = UvFace {
        offset: UvOffset { x: 0.0, y: 0.0 },
        mirror: UvMirror { x: false, y: false },
        angle: UvAngle(0),
    };

    for render_face in render_faces {
        let face_texture = render_face.texture.as_deref().unwrap_or(texture);
        let texture_key = face_texture as *const Texture as usize;
        let batch_index = *texture_indices.entry(texture_key).or_insert_with(|| {
            texture_batches.push(TextureBatch {
                texture: face_texture,
                vertices: Vec::new(),
            });
            texture_batches.len() - 1
        });

        let uv_face = if let Some(shape) = render_face.shape.as_ref() {
            match render_face.texture_face.as_str() {
                "front" => shape.texture_layout.front.as_ref(),
                "back" => shape.texture_layout.back.as_ref(),
                "left" => shape.texture_layout.left.as_ref(),
                "right" => shape.texture_layout.right.as_ref(),
                "top" => shape.texture_layout.top.as_ref(),
                "bottom" => shape.texture_layout.bottom.as_ref(),
                _ => None,
            }
        } else {
            None
        };

        let uv_face = match uv_face {
            Some(face) => face,
            None => {
                let use_default_uv = match render_face.shape.as_ref() {
                    Some(shape) => {
                        let has_any_layout = shape.texture_layout.front.is_some()
                            || shape.texture_layout.back.is_some()
                            || shape.texture_layout.left.is_some()
                            || shape.texture_layout.right.is_some()
                            || shape.texture_layout.top.is_some()
                            || shape.texture_layout.bottom.is_some();
                        !has_any_layout
                    }
                    None => true,
                };
                if use_default_uv {
                    &default_uv_face
                } else {
                    continue;
                }
            }
        };

        let (face_width, face_height) = if let Some(shape) = render_face.shape.as_ref() {
            let size = shape.settings.size.unwrap_or(Vector3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            });
            match render_face.texture_face.as_str() {
                "front" | "back" => (size.x, size.y),
                "left" | "right" => (size.z, size.y),
                "top" | "bottom" => (size.x, size.z),
                _ => (1.0, 1.0),
            }
        } else {
            (1.0, 1.0)
        };

        let tint_gradient = if let Some(ref tint) = render_face.tint_gradient {
            Some(tint.as_ref())
        } else if let Some(tc) = tint_config {
            render_face
                .node_name
                .as_ref()
                .and_then(|name| tc.get_tint_for_node(name))
        } else {
            None
        };

        let tint_index = tint_gradient
            .map(|tint| register_gradient(tint, &mut gradients, &mut gradient_indices))
            .unwrap_or(0);

        let mut face_uvs: Vec<(f32, f32)> =
            Vec::with_capacity(render_face.face_data.vertices.len());
        for vertex in &render_face.face_data.vertices {
            let (mut u, mut v) = vertex.uv;
            if config.bilinear_filtering {
                u = u.clamp(BILINEAR_EPSILON, 1.0 - BILINEAR_EPSILON);
                v = v.clamp(BILINEAR_EPSILON, 1.0 - BILINEAR_EPSILON);
            }
            let (tex_u, tex_v) = transform_uv_coords(uv_face, face_width, face_height, u, v);
            face_uvs.push((tex_u, tex_v));
        }

        let vertices = &render_face.screen_vertices;
        if vertices.len() < 3 {
            continue;
        }

        let batch = &mut texture_batches[batch_index];
        for i in 1..(vertices.len() - 1) {
            let indices = [0usize, i, i + 1];
            for &idx in &indices {
                let (screen_x, screen_y, depth) = vertices[idx];
                let ndc_x = screen_x / half_width - 1.0;
                let ndc_y = 1.0 - screen_y / half_height;
                let depth_norm = ((depth - DEPTH_BIAS) - near) / depth_span;
                let depth_norm = depth_norm.clamp(0.0, 1.0);
                let (uv_x, uv_y) = face_uvs[idx];
                batch.vertices.push(GpuVertex {
                    position: [ndc_x, ndc_y, depth_norm],
                    uv: [uv_x, uv_y],
                    tint_index,
                    normal: [
                        render_face.normal.x,
                        render_face.normal.y,
                        render_face.normal.z,
                    ],
                });
            }
        }
    }

    if texture_batches
        .iter()
        .all(|batch| batch.vertices.is_empty())
    {
        return Ok(RgbaImage::new(output_width, output_height));
    }

    let gradient_data = build_gradient_texture_data(&gradients);
    let gradient_rows = gradient_rows(gradients.len());

    let mut renderer = gpu_renderer()?;
    renderer.ensure_gradient(&gradient_data, gradient_rows)?;
    let target_size = config
        .final_output_size
        .unwrap_or((output_width, output_height));
    let needs_downscale = target_size.0 != output_width || target_size.1 != output_height;
    renderer.ensure_render_cache(output_width, output_height)?;
    renderer.ensure_readback_cache(target_size.0, target_size.1, needs_downscale)?;

    let mut gpu_batches = Vec::new();
    for batch in texture_batches.into_iter() {
        if batch.vertices.is_empty() {
            continue;
        }
        let texture_key = renderer.ensure_texture(batch.texture)?;
        let (texture_view, texture_width, texture_height, gradient_view) = {
            let cache = renderer
                .texture_cache
                .get(&texture_key)
                .ok_or_else(|| Error::Parse("GPU texture cache missing".to_string()))?;
            let gradient = renderer
                .gradient_cache
                .as_ref()
                .ok_or_else(|| Error::Parse("GPU gradient cache missing".to_string()))?;
            (&cache.view, cache.width, cache.height, &gradient.view)
        };

        let shader_config = ShaderConfig {
            texture_width: texture_width as f32,
            texture_height: texture_height as f32,
            bilinear: config.bilinear_filtering as u32,
            lighting_enabled: config.light_config.enabled as u32,
            light_dir: [
                config.light_config.light_direction.x,
                config.light_config.light_direction.y,
                config.light_config.light_direction.z,
            ],
            _pad0: 0.0,
            ambient: config.light_config.ambient,
            diffuse: config.light_config.diffuse,
            _pad1: [0.0, 0.0],
        };

        let uniform_buffer =
            renderer
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("gpu-renderer-uniforms"),
                    contents: bytemuck::bytes_of(&shader_config),
                    usage: wgpu::BufferUsages::UNIFORM,
                });

        let bind_group = renderer
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("gpu-renderer-bind-group"),
                layout: &renderer.bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(texture_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(gradient_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: uniform_buffer.as_entire_binding(),
                    },
                ],
            });

        let vertex_buffer = renderer
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("gpu-renderer-vertex-buffer"),
                contents: bytemuck::cast_slice(&batch.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });

        gpu_batches.push(GpuBatch {
            vertex_buffer,
            vertex_count: batch.vertices.len() as u32,
            bind_group,
            _uniform_buffer: uniform_buffer,
        });
    }

    if gpu_batches.is_empty() {
        return Ok(RgbaImage::new(output_width, output_height));
    }

    let render_cache = renderer
        .render_cache
        .as_ref()
        .ok_or_else(|| Error::Parse("GPU render cache missing".to_string()))?;
    let readback_cache = renderer
        .readback_cache
        .as_ref()
        .ok_or_else(|| Error::Parse("GPU readback cache missing".to_string()))?;

    let mut encoder = renderer
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("gpu-renderer-encoder"),
        });

    let mut first_pass = true;
    for batch in &gpu_batches {
        let color_ops = if first_pass {
            wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            }
        } else {
            wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }
        };
        let depth_ops = if first_pass {
            wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }
        } else {
            wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }
        };
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("gpu-renderer-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &render_cache.render_view,
                resolve_target: None,
                ops: color_ops,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &render_cache.depth_view,
                depth_ops: Some(depth_ops),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        render_pass.set_pipeline(&renderer.pipeline);
        render_pass.set_bind_group(0, &batch.bind_group, &[]);
        render_pass.set_vertex_buffer(0, batch.vertex_buffer.slice(..));
        render_pass.draw(0..batch.vertex_count, 0..1);
        drop(render_pass);
        first_pass = false;
    }

    if needs_downscale {
        let output_view = readback_cache
            .output_view
            .as_ref()
            .ok_or_else(|| Error::Parse("GPU output view missing".to_string()))?;
        let downscale_bind_group = renderer
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("gpu-downscale-bind-group"),
                layout: &renderer.downscale_pipeline.bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&render_cache.render_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(
                            &renderer.downscale_pipeline.sampler,
                        ),
                    },
                ],
            });
        let mut downscale_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("gpu-downscale-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        downscale_pass.set_pipeline(&renderer.downscale_pipeline.pipeline);
        downscale_pass.set_bind_group(0, &downscale_bind_group, &[]);
        downscale_pass.set_vertex_buffer(0, renderer.downscale_pipeline.vertex_buffer.slice(..));
        downscale_pass.draw(0..renderer.downscale_pipeline.vertex_count, 0..1);
        drop(downscale_pass);
    }

    let readback_texture = if needs_downscale {
        readback_cache
            .output_texture
            .as_ref()
            .ok_or_else(|| Error::Parse("GPU output texture missing".to_string()))?
    } else {
        &render_cache.render_texture
    };

    copy_output_to_buffer(
        &mut encoder,
        readback_texture,
        &readback_cache.output_buffer,
        target_size.0,
        target_size.1,
        readback_cache.padded_bytes_per_row,
    );
    renderer.queue.submit(Some(encoder.finish()));

    read_output_buffer(
        &renderer.device,
        &readback_cache.output_buffer,
        target_size.0,
        target_size.1,
        readback_cache.padded_bytes_per_row,
    )
}

fn sanitize_depth_range(depth_range: (f32, f32)) -> (f32, f32) {
    let (near, far) = depth_range;
    if near.is_finite() && far.is_finite() && far > near {
        (near, far)
    } else {
        (0.1, 1000.0)
    }
}

fn register_gradient(
    gradient: &TintGradient,
    gradients: &mut Vec<TintGradient>,
    gradient_indices: &mut HashMap<usize, u32>,
) -> u32 {
    let key = gradient as *const TintGradient as usize;
    if let Some(index) = gradient_indices.get(&key) {
        return *index;
    }
    gradients.push(gradient.clone());
    let index = gradients.len() as u32;
    gradient_indices.insert(key, index);
    index
}

fn gradient_rows(gradient_count: usize) -> u32 {
    gradient_count.max(1) as u32
}

fn hash_gradient_data(data: &[u8], rows: u32) -> u64 {
    let mut hasher = DefaultHasher::new();
    rows.hash(&mut hasher);
    data.hash(&mut hasher);
    hasher.finish()
}

fn build_gradient_texture_data(gradients: &[TintGradient]) -> Vec<u8> {
    let row_count = gradient_rows(gradients.len()) as usize;
    let mut data = Vec::with_capacity(row_count * GRADIENT_WIDTH as usize * 4);
    if gradients.is_empty() {
        let identity = TintGradient::identity();
        for i in 0..GRADIENT_WIDTH {
            let pixel = identity.lookup_u8(i as u8);
            data.extend_from_slice(&pixel.0);
        }
        return data;
    }

    for gradient in gradients {
        for i in 0..GRADIENT_WIDTH {
            let pixel = gradient.lookup_u8(i as u8);
            data.extend_from_slice(&pixel.0);
        }
    }

    data
}

fn upload_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    width: u32,
    height: u32,
    data: &[u8],
) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });

    let (padded_bytes_per_row, padded_data) = pad_texture_data(width, height, data);

    queue.write_texture(
        wgpu::ImageCopyTexture {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &padded_data,
        wgpu::ImageDataLayout {
            offset: 0,
            bytes_per_row: Some(padded_bytes_per_row),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );

    texture
}

fn pad_texture_data(width: u32, height: u32, data: &[u8]) -> (u32, Vec<u8>) {
    let bytes_per_pixel = 4u32;
    let unpadded_bytes_per_row = width * bytes_per_pixel;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_bytes_per_row = ((unpadded_bytes_per_row + align - 1) / align) * align;

    if padded_bytes_per_row == unpadded_bytes_per_row {
        return (padded_bytes_per_row, data.to_vec());
    }

    let mut padded = vec![0u8; (padded_bytes_per_row * height) as usize];
    let row_size = unpadded_bytes_per_row as usize;
    let padded_row_size = padded_bytes_per_row as usize;
    for row in 0..height as usize {
        let src_offset = row * row_size;
        let dst_offset = row * padded_row_size;
        padded[dst_offset..dst_offset + row_size]
            .copy_from_slice(&data[src_offset..src_offset + row_size]);
    }

    (padded_bytes_per_row, padded)
}

fn padded_bytes_per_row(width: u32) -> u32 {
    let bytes_per_pixel = 4u32;
    let unpadded_bytes_per_row = width.max(1) * bytes_per_pixel;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    ((unpadded_bytes_per_row + align - 1) / align) * align
}

fn create_output_buffer(device: &wgpu::Device, width: u32, height: u32) -> (wgpu::Buffer, u32) {
    let padded_bytes_per_row = padded_bytes_per_row(width);
    let size = padded_bytes_per_row as u64 * height.max(1) as u64;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("gpu-renderer-output-buffer"),
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    (buffer, padded_bytes_per_row)
}

fn copy_output_to_buffer(
    encoder: &mut wgpu::CommandEncoder,
    texture: &wgpu::Texture,
    buffer: &wgpu::Buffer,
    width: u32,
    height: u32,
    padded_bytes_per_row: u32,
) {
    encoder.copy_texture_to_buffer(
        wgpu::ImageCopyTexture {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::ImageCopyBuffer {
            buffer,
            layout: wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height.max(1)),
            },
        },
        wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
    );
}

fn read_output_buffer(
    device: &wgpu::Device,
    buffer: &wgpu::Buffer,
    width: u32,
    height: u32,
    padded_bytes_per_row: u32,
) -> Result<RgbaImage> {
    let bytes_per_pixel = 4usize;
    let unpadded_bytes_per_row = width.max(1) as usize * bytes_per_pixel;
    let padded_bytes_per_row = padded_bytes_per_row as usize;
    let buffer_slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer_slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    device.poll(wgpu::Maintain::Wait);
    rx.recv()
        .map_err(|e| Error::Parse(format!("Failed to map GPU buffer: {}", e)))?
        .map_err(|e| Error::Parse(format!("Failed to map GPU buffer: {}", e)))?;

    let data = buffer_slice.get_mapped_range();
    let mut pixels = vec![0u8; unpadded_bytes_per_row * height.max(1) as usize];
    for row in 0..height.max(1) as usize {
        let src_offset = row * padded_bytes_per_row;
        let dst_offset = row * unpadded_bytes_per_row;
        pixels[dst_offset..dst_offset + unpadded_bytes_per_row]
            .copy_from_slice(&data[src_offset..src_offset + unpadded_bytes_per_row]);
    }
    drop(data);
    buffer.unmap();

    RgbaImage::from_raw(width.max(1), height.max(1), pixels)
        .ok_or_else(|| Error::Parse("Failed to build output image".to_string()))
}

const SHADER_SOURCE: &str = r#"
struct Config {
    texture_width: f32,
    texture_height: f32,
    bilinear: u32,
    lighting_enabled: u32,
    light_dir: vec3<f32>,
    _pad0: f32,
    ambient: f32,
    diffuse: f32,
    _pad1: vec2<f32>,
};

@group(0) @binding(0) var base_texture: texture_2d<f32>;
@group(0) @binding(1) var gradient_texture: texture_2d<f32>;
@group(0) @binding(2) var<uniform> config: Config;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) tint_index: u32,
    @location(3) normal: vec3<f32>,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint_index: u32,
    @location(2) normal: vec3<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    output.position = vec4<f32>(input.position, 1.0);
    output.uv = input.uv;
    output.tint_index = input.tint_index;
    output.normal = input.normal;
    return output;
}

fn load_pixel(pixel: vec2<f32>) -> vec4<f32> {
    let width = config.texture_width;
    let height = config.texture_height;
    let x = clamp(floor(pixel.x), 0.0, width - 1.0);
    let y = clamp(floor(pixel.y), 0.0, height - 1.0);
    return textureLoad(base_texture, vec2<i32>(i32(x), i32(y)), 0);
}

fn sample_nearest(pixel: vec2<f32>) -> vec4<f32> {
    return load_pixel(pixel);
}

fn sample_bilinear(pixel: vec2<f32>) -> vec4<f32> {
    let width = config.texture_width;
    let height = config.texture_height;
    let uv = vec2<f32>(pixel.x / width, pixel.y / height);
    let x = uv.x * width;
    let y = uv.y * height;
    let x0 = clamp(floor(x), 0.0, width - 1.0);
    let y0 = clamp(floor(y), 0.0, height - 1.0);
    let x1 = min(x0 + 1.0, width - 1.0);
    let y1 = min(y0 + 1.0, height - 1.0);
    let fx = x - x0;
    let fy = y - y0;

    let p00 = textureLoad(base_texture, vec2<i32>(i32(x0), i32(y0)), 0);
    let p10 = textureLoad(base_texture, vec2<i32>(i32(x1), i32(y0)), 0);
    let p01 = textureLoad(base_texture, vec2<i32>(i32(x0), i32(y1)), 0);
    let p11 = textureLoad(base_texture, vec2<i32>(i32(x1), i32(y1)), 0);

    let alpha_threshold = 128.0 / 255.0;
    let alphas = vec4<f32>(p00.a, p10.a, p01.a, p11.a);
    let has_opaque = any(alphas >= vec4<f32>(alpha_threshold));
    let has_transparent = any(alphas < vec4<f32>(alpha_threshold));
    if has_opaque && has_transparent {
        let nearest_x = select(x0, x1, fx >= 0.5);
        let nearest_y = select(y0, y1, fy >= 0.5);
        return textureLoad(base_texture, vec2<i32>(i32(nearest_x), i32(nearest_y)), 0);
    }

    let top = p00 * (1.0 - fx) + p10 * fx;
    let bottom = p01 * (1.0 - fx) + p11 * fx;
    return top * (1.0 - fy) + bottom * fy;
}

fn apply_tint(color: vec4<f32>, tint_index: u32) -> vec4<f32> {
    if tint_index == 0u {
        return color;
    }
    let rgb_u8 = vec3<u32>(
        u32(round(color.r * 255.0)),
        u32(round(color.g * 255.0)),
        u32(round(color.b * 255.0))
    );
    let min_val = min(rgb_u8.r, min(rgb_u8.g, rgb_u8.b));
    let max_val = max(rgb_u8.r, max(rgb_u8.g, rgb_u8.b));
    if max_val - min_val > 1u {
        return color;
    }
    let luminance = (rgb_u8.r + rgb_u8.g + rgb_u8.b) / 3u;
    let row = i32(tint_index - 1u);
    let gradient = textureLoad(gradient_texture, vec2<i32>(i32(luminance), row), 0);
    return vec4<f32>(gradient.rgb, color.a);
}

fn apply_lighting(color: vec4<f32>, normal: vec3<f32>) -> vec4<f32> {
    if config.lighting_enabled == 0u {
        return color;
    }
    let n_dot_l = max(dot(normalize(normal), normalize(config.light_dir)), 0.0);
    let lighting = min(config.ambient + config.diffuse * n_dot_l, 1.0);
    let linear = pow(color.rgb, vec3<f32>(2.2)) * lighting;
    let lit = pow(linear, vec3<f32>(1.0 / 2.2));
    return vec4<f32>(lit, color.a);
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let base = select(sample_nearest(input.uv), sample_bilinear(input.uv), config.bilinear == 1u);
    if base.a <= 0.0 {
        discard;
    }
    let tinted = apply_tint(base, input.tint_index);
    return apply_lighting(tinted, input.normal);
}
"#;

const DOWNSCALE_SHADER: &str = r#"
struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@group(0) @binding(0) var source_texture: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    output.position = vec4<f32>(input.position, 0.0, 1.0);
    output.uv = input.uv;
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(source_texture, source_sampler, input.uv);
}
"#;
