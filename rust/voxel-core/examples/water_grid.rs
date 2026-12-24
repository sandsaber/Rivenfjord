//! Best case for pooling. Measure a static wet plane without Godot or rendering.
use std::hint::black_box;
use std::time::Instant;
use voxel_core::destruction::flood::{adaptive_grid_step, grid_step};

fn main() {
    println!("width,height,volumes,uniform_us,adaptive_us");
    for (width, height) in [(32, 48), (128, 128), (256, 256)] {
        let n = width * height;
        let water = vec![100_000; n];
        let field = vec![0.; 4 * n];
        let mut layout = vec![0; n];
        let mut samples = [Vec::new(), Vec::new()];
        let repetitions = 1_048_576 / n;
        for round in 0..12 {
            for mode in [round % 2, 1 - round % 2] {
                let start = Instant::now();
                for _ in 0..repetitions {
                    let step = if mode == 0 {
                        grid_step(width, 0.5, &water, &field, 1. / 60.).unwrap()
                    } else {
                        let (step, next) =
                            adaptive_grid_step(width, 0.5, &water, &field, 1. / 60., &layout)
                                .unwrap();
                        layout = next;
                        step
                    };
                    black_box(step);
                }
                if round >= 2 {
                    samples[mode].push(start.elapsed().as_secs_f64() * 1e6 / repetitions as f64);
                }
            }
        }
        let (step, _) = adaptive_grid_step(width, 0.5, &water, &field, 1. / 60., &layout).unwrap();
        assert_eq!(step.water, water);
        assert!(step.flux.iter().all(|&v| v == 0));
        let volumes = n - 3 * (layout.iter().filter(|&&v| v == 2).count() / 4);
        let [uniform, adaptive] = samples.map(|mut times| {
            times.sort_by(f64::total_cmp);
            (times[4] + times[5]) / 2.
        });
        println!("{width},{height},{volumes},{uniform:.2},{adaptive:.2}");
    }
}
