//! Turns the shader of the screen, which is written once in WGSL, into Metal and HLSL.

use std::{env, error::Error, fs, path::Path};

use naga::back::{hlsl, msl};
use naga::valid::{Capabilities, ValidationFlags, Validator};
use naga::{ResourceBinding, ShaderStage};

const SOURCE: &str = "src/crt.wgsl";
/// Group 0: the parameters, a direction, a sampler, and four textures.
const SAMPLER: u32 = 2;
const TEXTURES: std::ops::Range<u32> = 3..7;

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={SOURCE}");
    if env::var_os("CARGO_CFG_WINDOWS").is_some() {
        println!("cargo:rerun-if-changed=packaging/icon.ico");
        embed_resource::compile("packaging/icon.rc", embed_resource::NONE).manifest_optional()?;
    }
    let source = fs::read_to_string(SOURCE)?;
    let module = naga::front::wgsl::parse_str(&source)
        .map_err(|error| error.emit_to_string_with_path(&source, SOURCE))?;
    let info = Validator::new(ValidationFlags::all(), Capabilities::default())
        .validate(&module)
        .map_err(|error| error.emit_to_string_with_path(&source, SOURCE))?;
    let out = env::var("OUT_DIR")?;
    let out = Path::new(&out);
    fs::write(out.join("crt.metal"), metal(&module, &info)?)?;
    fs::write(out.join("crt.hlsl"), hlsl(&module, &info)?)?;
    Ok(())
}

fn binding(binding: u32) -> ResourceBinding {
    ResourceBinding { group: 0, binding }
}

fn metal(module: &naga::Module, info: &naga::valid::ModuleInfo) -> Result<String, Box<dyn Error>> {
    let mut resources = msl::EntryPointResources::default();
    for buffer in 0..2 {
        let target = msl::BindTarget {
            buffer: Some(buffer),
            ..Default::default()
        };
        resources.resources.insert(binding(buffer.into()), target);
    }
    let sampler = msl::BindTarget {
        sampler: Some(msl::BindSamplerTarget::Inline(0)),
        ..Default::default()
    };
    resources.resources.insert(binding(SAMPLER), sampler);
    for (slot, texture) in TEXTURES.enumerate() {
        let target = msl::BindTarget {
            texture: Some(slot as u8),
            ..Default::default()
        };
        resources.resources.insert(binding(texture), target);
    }
    let entries = module.entry_points.iter();
    let options = msl::Options {
        lang_version: (2, 4),
        per_entry_point_map: entries
            .map(|entry| (entry.name.clone(), resources.clone()))
            .collect(),
        inline_samplers: vec![msl::sampler::InlineSampler {
            address: [msl::sampler::Address::ClampToEdge; 3],
            mag_filter: msl::sampler::Filter::Linear,
            min_filter: msl::sampler::Filter::Linear,
            ..Default::default()
        }],
        fake_missing_bindings: false,
        ..Default::default()
    };
    let (text, translated) = msl::write_string(module, info, &options, &Default::default())?;
    for (entry, name) in module.entry_points.iter().zip(translated.entry_point_names) {
        assert_eq!(
            entry.name, name?,
            "the renderer looks entry points up by name"
        );
    }
    Ok(text)
}

fn hlsl(module: &naga::Module, info: &naga::valid::ModuleInfo) -> Result<String, Box<dyn Error>> {
    let mut options = hlsl::Options {
        shader_model: hlsl::ShaderModel::V5_0,
        fake_missing_bindings: false,
        ..Default::default()
    };
    let register = |register| hlsl::BindTarget {
        register,
        ..Default::default()
    };
    for buffer in 0..2 {
        options
            .binding_map
            .insert(binding(buffer), register(buffer));
    }
    options.binding_map.insert(binding(SAMPLER), register(0));
    for (slot, texture) in TEXTURES.enumerate() {
        options
            .binding_map
            .insert(binding(texture), register(slot as u32));
    }
    let group = hlsl::SamplerIndexBufferKey { group: 0 };
    options
        .sampler_buffer_binding_map
        .insert(group, register(9));
    let mut text = String::new();
    let translated =
        hlsl::Writer::new(&mut text, &options, &Default::default()).write(module, info, None)?;
    for (entry, name) in module.entry_points.iter().zip(translated.entry_point_names) {
        assert_eq!(
            entry.name, name?,
            "the renderer looks entry points up by name"
        );
        assert!(matches!(
            entry.stage,
            ShaderStage::Vertex | ShaderStage::Fragment
        ));
    }
    // Samplers come out of a heap, which Direct3D 11 does not have. There is only one, so bind it.
    let mut samplers = 0;
    let lines = text.lines().filter_map(|line| {
        if line.starts_with("static const SamplerState") {
            samplers += 1;
            let name = line.split_whitespace().nth(3)?;
            return Some(format!("SamplerState {name} : register(s0);"));
        }
        let heap = line.contains("SamplerHeap[") || line.contains("SamplerIndexArray");
        (!heap).then(|| line.to_string())
    });
    let text = lines.collect::<Vec<_>>().join("\n");
    assert_eq!(samplers, 1, "the one sampler was found");
    assert!(
        !text.contains("nagaSampler"),
        "nothing uses the heap anymore"
    );
    Ok(text)
}
