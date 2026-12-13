//! Шейдер проверяется без видеокарты: ошибка в нём роняет окно на старте.

#![cfg(feature = "gpu")]
use dimaster_render::validate_wgsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};

#[test]
fn shader_parses_and_validates() {
    let source = include_str!("../src/backend/gpu/shader.wgsl");
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    Validator::new(ValidationFlags::all(), Capabilities::default())
        .validate(&module)
        .unwrap();
}

#[test]
fn custom_bg_and_post_wgsl_validate() {
    let bg = "@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
        let wave = 0.5 + 0.5 * sin(params.time + in.uv.x * 6.0);
        return vec4<f32>(params.background.rgb * (0.8 + 0.2 * wave), params.opacity);
    }";
    validate_wgsl(bg, false).unwrap();

    let post = "@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
        let c = textureSample(screen_tex, screen_samp, in.uv);
        let scan = 0.92 + 0.08 * sin(in.uv.y * params.resolution.y * 3.14159);
        return vec4<f32>(c.rgb * scan, c.a);
    }";
    validate_wgsl(post, true).unwrap();
}

#[test]
fn invalid_wgsl_returns_error() {
    assert!(validate_wgsl("@fragment fn fs_main() { broken }", false).is_err());
}
