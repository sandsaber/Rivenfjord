//! Check how the harbour policy transfers to other doorway widths.
//! Run from rust/ with cargo run --locked -p voxel-core --example crowd_routes.
use voxel_core::terrain::crowd_grid::CrowdGrid;

const WIDTH: usize = 25;
const HEIGHT: usize = 21;

fn evacuate(blocked: &[u8], starts: &[i32], forecast: bool) -> (usize, usize) {
    let mut grid = CrowdGrid::default();
    let exits: Vec<_> = (0..WIDTH as i32).collect();
    assert!(grid.configure(WIDTH, blocked, &exits));
    let mut people = starts.to_vec();
    let mut waits = 0;
    for step in 0..500 {
        if people.is_empty() {
            return (step, waits);
        }
        let next = if forecast {
            grid.advance_balanced(&people)
        } else {
            grid.advance(&people)
        }
        .expect("every starting cell has a route");
        for (i, (&from, &to)) in people.iter().zip(&next).enumerate() {
            assert_eq!(blocked[to as usize], 0);
            assert!(!next[..i].contains(&to));
            if let Some(j) = people.iter().position(|&p| p == to) {
                assert_eq!(next[j] - to, to - from);
            }
            waits += usize::from(from == to);
        }
        people = next.into_iter().filter(|&p| p >= WIDTH as i32).collect();
    }
    panic!("evacuation stalled")
}

fn main() {
    println!(
        "left_width,right_width,people,direct_steps,forecast_steps,direct_waits,forecast_waits"
    );
    for left in 1..=4 {
        for right in 1..=4 {
            let mut blocked = [0; WIDTH * HEIGHT];
            for z in 8..11 {
                let row = &mut blocked[z * WIDTH..(z + 1) * WIDTH];
                row.fill(1);
                row[4..4 + left].fill(0);
                row[21 - right..21].fill(0);
            }
            for n in [1, 10, 50, 100] {
                let starts: Vec<_> = (0..n)
                    .map(|i| (16 * WIDTH + (37 * i + 12) % 125) as i32)
                    .collect();
                let (a, wa) = evacuate(&blocked, &starts, false);
                let (b, wb) = evacuate(&blocked, &starts, true);
                println!("{left},{right},{n},{a},{b},{wa},{wb}");
            }
        }
    }
}
