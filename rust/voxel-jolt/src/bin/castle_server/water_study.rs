//! Study only. Use the actual seven breach masks and leave live saves unchanged.
use super::{Panel, TOTAL, V};
use std::hint::black_box;
use std::time::Instant;

struct Edge {
    z: f64,
    change: f64,
    width: f64,
    area: f64,
}

fn profile(rows: &[V]) -> Vec<Edge> {
    let mut changes = Vec::new();
    for row in rows {
        let (z, w, h) = (row.x as f64, row.y as f64, row.z as f64);
        changes.extend([(z, w), (z + h, -w)]);
    }
    changes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut result = Vec::new();
    let mut prev = 0.;
    let mut area = 0.;
    let mut width = 0.;
    let mut it = changes.into_iter().peekable();
    while let Some((z, mut change)) = it.next() {
        while it.peek().is_some_and(|p| p.0 == z) {
            change += it.next().unwrap().1;
        }
        if change == 0. {
            continue;
        }
        area += (z - prev) * width;
        width += change;
        result.push(Edge {
            z,
            change,
            width,
            area,
        });
        prev = z;
    }
    result
}

// Discharge divided by Cd * sqrt(2g). The submerged area shares one head.
// Above the tailwater each width jump contributes an integrated free jet.
fn edges(data: &[Edge], high: f64, low: f64) -> f64 {
    let n = data.partition_point(|e| e.z <= low);
    let mut sum = 0.;
    if n > 0 {
        let e = &data[n - 1];
        let head = high - low;
        sum = (e.area + e.width * (low - e.z + 2. / 3. * head)) * head.sqrt();
    }
    for edge in &data[n..] {
        let d = high - edge.z;
        if d <= 0. {
            break;
        }
        sum += 2. / 3. * edge.change * d * d.sqrt();
    }
    sum.max(0.)
}

fn midpoint(rows: &[V], high: f64, low: f64) -> f64 {
    let mut sum = 0.;
    for r in rows {
        let b = r.x as f64;
        let wet = (r.z as f64).min(high - b);
        if wet <= 0. {
            break;
        }
        sum += r.y as f64 * wet * (high - low.max(b + wet * 0.5)).sqrt();
    }
    sum
}

fn reference(rows: &[V], high: f64, low: f64) -> f64 {
    let mut sum = 0.;
    for r in rows {
        let b = r.x as f64;
        let wet = (r.z as f64).min(high - b);
        if wet <= 0. {
            break;
        }
        let dz = wet / 1024.;
        for k in 0..1024 {
            sum += r.y as f64 * dz * (high - low.max(b + (k as f64 + 0.5) * dz)).sqrt();
        }
    }
    sum
}

fn samples() -> Vec<(f64, f64)> {
    (0..=256)
        .map(|i| {
            let v = TOTAL as f64 / 1e6;
            let a = v * (1. - i as f64 / 256.) / 32.;
            let b = v * (i as f64 / 256.) / 24.;
            (a.max(b), a.min(b))
        })
        .collect()
}

#[test]
fn integrated_profiles_cover_the_seven_breaches() {
    let panel = Panel::new(true).unwrap();
    assert_eq!(edges(&profile(&[]), 1., 0.), 0.);
    let mut error = [0_f64; 2];
    let mut worst = [0_f64; 2];
    let mut count = 0;
    for cut in &panel.cuts[1..] {
        let p = profile(&cut.rows);
        println!("rows={} jumps={}", cut.rows.len(), p.len());
        assert_eq!(edges(&p, 2., 2.), 0.);
        for (h, l) in samples() {
            let expected = reference(&cut.rows, h, l);
            for (i, q) in [midpoint(&cut.rows, h, l), edges(&p, h, l)]
                .into_iter()
                .enumerate()
            {
                let diff = (q - expected).abs() * 0.62 * (2. * 9.81_f64).sqrt() * 1e6 / 60.;
                error[i] += diff;
                worst[i] = worst[i].max(diff);
            }
            count += 1;
        }
    }
    println!(
        "cases={count} mean_ml_per_step={:?} worst_ml_per_step={worst:?}",
        error.map(|x| x / count as f64)
    );
    assert!(worst[1] < 0.1 && error[1] < error[0]);
}

fn time(input: &[(f64, f64)], eval: impl Fn(usize, f64, f64) -> f64) -> f64 {
    let mut times = [0.; 7];
    for duration in &mut times {
        let start = Instant::now();
        for _ in 0..150 {
            for i in 0..7 {
                for &(h, l) in black_box(input) {
                    black_box(eval(i, h, l));
                }
            }
        }
        *duration = start.elapsed().as_secs_f64() * 1e9 / (150 * 7 * input.len()) as f64;
    }
    times.sort_by(f64::total_cmp);
    times[3]
}

#[test]
#[ignore = "manual release timing on a quiet host"]
fn time_water_profiles() {
    let panel = Panel::new(true).unwrap();
    let levels = samples();
    for layout in ["cellar", "rectangle", "slots"] {
        let rows: Vec<_> = panel.cuts[1..]
            .iter()
            .map(|cut| {
                if layout != "cellar" {
                    (0..56)
                        .map(|i| {
                            V::new(
                                i as f32 / 16.,
                                1.,
                                if layout == "rectangle" {
                                    1. / 16.
                                } else {
                                    1. / 32.
                                },
                            )
                        })
                        .collect()
                } else {
                    cut.rows.clone()
                }
            })
            .collect();
        let data: Vec<_> = rows.iter().map(|r| profile(r)).collect();
        let mid = time(&levels, |i, h, l| midpoint(&rows[i], h, l));
        let compact = time(&levels, |i, h, l| edges(&data[i], h, l));
        println!(
            "layout={layout} midpoint_ns={mid:.2} edges_ns={compact:.2} ratio={:.2}",
            mid / compact
        );
    }
}
