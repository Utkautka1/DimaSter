#![allow(clippy::too_many_lines)] // Criterion suites keep each benchmark setup beside its measured operation.

use criterion::{Criterion, criterion_group, criterion_main};
use dimaster_render::damage::{Band, Damage};
use dimaster_render::frame::Quad;
use dimaster_render::raster::{Canvas, Texture, premultiplied};
use std::hint::black_box;

fn make_atlas(side: usize) -> Vec<u8> {
    let mut data = vec![0u8; side * side * 4];
    for (i, px) in data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *px = [220, 220, 220, ((i % 256) as u8).max(32)];
    }
    data
}

fn bench_clear(c: &mut Criterion) {
    let (w, h) = (1920, 1080);
    let mut pixels = vec![0u32; w * h];
    let bg = premultiplied(0x1e1e2e, 0.95);
    c.bench_function("cpu_clear_1080p", |b| {
        b.iter(|| {
            let mut canvas = Canvas {
                pixels: &mut pixels,
                width: w,
                height: h,
                clip: 0..h,
            };
            canvas.clear(black_box(bg));
        });
    });
}

fn bench_solid_quads(c: &mut Criterion) {
    let (w, h) = (1920, 1080);
    let mut pixels = vec![0u32; w * h];
    let atlas_data = make_atlas(256);
    let atlas = Texture {
        data: &atlas_data,
        width: 256,
        height: 256,
    };
    let quads: Vec<Quad> = (0..4000)
        .map(|i| Quad {
            position: [((i % 160) * 12) as f32, ((i / 160) * 24) as f32],
            size: [12.0, 24.0],
            uv: [-1.0, 0.0],
            color: 0x0031_3244,
            uv_size: [0.0, 0.0],
        })
        .collect();
    c.bench_function("cpu_solid_quads_4000", |b| {
        b.iter(|| {
            let mut canvas = Canvas {
                pixels: &mut pixels,
                width: w,
                height: h,
                clip: 0..h,
            };
            for q in &quads {
                canvas.quad(black_box(q), atlas);
            }
        });
    });
}

fn bench_glyph_quads(c: &mut Criterion) {
    let (w, h) = (1920, 1080);
    let mut pixels = vec![0xff1e_1e2eu32; w * h];
    let atlas_data = make_atlas(256);
    let atlas = Texture {
        data: &atlas_data,
        width: 256,
        height: 256,
    };
    let quads: Vec<Quad> = (0..4000)
        .map(|i| Quad {
            position: [((i % 160) * 12) as f32, ((i / 160) * 24) as f32],
            size: [10.0, 20.0],
            uv: [0.05, 0.05],
            color: 0x00cd_d6f4,
            uv_size: [0.05, 0.05],
        })
        .collect();
    c.bench_function("cpu_glyph_quads_4000", |b| {
        b.iter(|| {
            let mut canvas = Canvas {
                pixels: &mut pixels,
                width: w,
                height: h,
                clip: 0..h,
            };
            for q in &quads {
                canvas.quad(black_box(q), atlas);
            }
        });
    });
}

fn bench_image_blit(c: &mut Criterion) {
    let (w, h) = (1920, 1080);
    let mut pixels = vec![0xff1e_1e2eu32; w * h];
    let img_data = make_atlas(512);
    let img = Texture {
        data: &img_data,
        width: 512,
        height: 512,
    };
    let q = Quad {
        position: [100.0, 100.0],
        size: [512.0, 512.0],
        uv: [0.0, 0.0],
        color: 0xffff_ffff,
        uv_size: [1.0, 1.0],
    };
    c.bench_function("cpu_image_512x512", |b| {
        b.iter(|| {
            let mut canvas = Canvas {
                pixels: &mut pixels,
                width: w,
                height: h,
                clip: 0..h,
            };
            canvas.image(black_box(&q), img);
        });
    });
}

fn bench_damage_band(c: &mut Criterion) {
    let (w, h) = (1920, 1080);
    let mut pixels = vec![0xff1e_1e2eu32; w * h];
    let atlas_data = make_atlas(256);
    let atlas = Texture {
        data: &atlas_data,
        width: 256,
        height: 256,
    };
    let quads: Vec<Quad> = (0..160)
        .map(|i| Quad {
            position: [(i * 12) as f32, 240.0],
            size: [10.0, 20.0],
            uv: [0.05, 0.05],
            color: 0x00cd_d6f4,
            uv_size: [0.05, 0.05],
        })
        .collect();
    c.bench_function("cpu_damage_band_1080p", |b| {
        b.iter(|| {
            let mut canvas = Canvas {
                pixels: &mut pixels,
                width: w,
                height: h,
                clip: 240..264,
            };
            for q in &quads {
                canvas.quad(black_box(q), atlas);
            }
        });
    });
}

fn bench_scroll_copy(c: &mut Criterion) {
    let (w, h) = (1920, 1080);
    let mut pixels = vec![0xff1e_1e2eu32; w * h];
    c.bench_function("cpu_scroll_copy_1080p", |b| {
        b.iter(|| {
            pixels.copy_within(24 * w..h * w, 0);
            black_box(&pixels);
        });
    });
}

fn bench_damage_plan(c: &mut Criterion) {
    let mut dmg = Damage::default();
    let prev: Vec<Band> = (0..45)
        .map(|i| Band::new(i * 24..(i + 1) * 24, i as u64))
        .collect();
    let mut next: Vec<Band> = (1..46)
        .map(|i| Band::new((i - 1) * 24..i * 24, i as u64))
        .collect();
    next[20] = Band::new(20 * 24..21 * 24, 0xdead_beef);
    dmg.remember(prev);
    c.bench_function("cpu_damage_plan_45rows", |b| {
        b.iter(|| {
            let plan = dmg.plan(black_box(&next), 1);
            black_box(plan);
        });
    });
}

fn bench_full_frame_raster(c: &mut Criterion) {
    let (w, h) = (1920, 1080);
    let mut pixels = vec![0u32; w * h];
    let atlas_data = make_atlas(256);
    let atlas = Texture {
        data: &atlas_data,
        width: 256,
        height: 256,
    };
    let bg_quads: Vec<Quad> = (0..7200)
        .map(|i| Quad {
            position: [((i % 160) * 12) as f32, ((i / 160) * 24) as f32],
            size: [12.0, 24.0],
            uv: [-1.0, 0.0],
            color: 0x0031_3244,
            uv_size: [0.0, 0.0],
        })
        .collect();
    let glyph_quads: Vec<Quad> = (0..7200)
        .map(|i| Quad {
            position: [((i % 160) * 12) as f32, ((i / 160) * 24) as f32],
            size: [10.0, 20.0],
            uv: [0.05, 0.05],
            color: 0x00cd_d6f4,
            uv_size: [0.05, 0.05],
        })
        .collect();
    let bg = premultiplied(0x1e1e2e, 0.95);
    c.bench_function("cpu_full_frame_1080p", |b| {
        b.iter(|| {
            let mut canvas = Canvas {
                pixels: &mut pixels,
                width: w,
                height: h,
                clip: 0..h,
            };
            canvas.clear(bg);
            for q in &bg_quads {
                canvas.quad(q, atlas);
            }
            for q in &glyph_quads {
                canvas.quad(q, atlas);
            }
            black_box(&canvas.pixels[0]);
        });
    });
}

criterion_group!(
    benches,
    bench_clear,
    bench_solid_quads,
    bench_glyph_quads,
    bench_image_blit,
    bench_damage_band,
    bench_scroll_copy,
    bench_damage_plan,
    bench_full_frame_raster
);
criterion_main!(benches);
