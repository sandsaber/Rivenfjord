use voxel_core::{
    math::Color8,
    meshers::cubes::{
        greedy::{build_greedy_cubes, build_packed_cubes},
        simple::build_simple_cubes,
        CubesArrays,
    },
};

fn colour(c: u32) -> Color8 {
    // IDs 1 and 5 alias visually. Raw keys must still control merging.
    Color8::new((c % 4) as u8, 17, 91, [0, 255, 1, 254][(c % 4) as usize])
}

fn check(size: [i32; 3], data: &[u32]) {
    let mut plain: [CubesArrays; 2] = Default::default();
    let mut packed: [CubesArrays; 2] = Default::default();
    let mut unit: [CubesArrays; 2] = Default::default();
    build_greedy_cubes(&mut plain, data, size, colour);
    build_packed_cubes(&mut packed, data, size, colour);
    build_simple_cubes(&mut unit, data, size, colour);
    for ((a, b), c) in plain.iter().zip(&packed).zip(&unit) {
        assert_eq!(a.positions, b.positions);
        assert_eq!(a.normals, b.normals);
        assert_eq!(a.colors, b.colors);
        assert_eq!(a.indices, b.indices);
        assert_eq!(a.uvs, b.uvs);
        let area: usize = b
            .positions
            .chunks_exact(4)
            .map(|p| {
                let span = |i: usize| {
                    (0..3)
                        .map(|axis| (p[i][axis] - p[0][axis]).abs() as usize)
                        .sum::<usize>()
                };
                span(1) * span(2)
            })
            .sum();
        assert_eq!(area * 2, c.triangle_count());
    }
}

#[test]
fn all_three_alpha_classes_on_every_two_cell_cube() {
    for mut n in 0..3usize.pow(8) {
        let mut data = [0; 64];
        for i in 0..8 {
            let at = 21 + (i & 1) + 4 * ((i >> 1) & 1) + 16 * (i >> 2);
            data[at] = (n % 3) as u32;
            n /= 3;
        }
        check([4; 3], &data);
    }
}

#[test]
fn random_halos_word_boundaries_and_fallback() {
    let mut state = 0x5168u32;
    for h in [2, 3, 7, 16, 63, 64, 65, 66, 67, 127, 128, 129, 130, 131] {
        for size in [[7, h, 11], [h, 8, 7], [5, 11, h]] {
            let data: Vec<_> = (0..size.iter().product::<i32>())
                .map(|_| {
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    state >> 29
                })
                .collect();
            check(size, &data);
        }
    }
}

#[test]
fn deck_reuse_preserves_holes_and_material_boundaries() {
    let size = [34, 66, 18];
    let mut data = vec![0; 34 * 66 * 18];
    for z in 1..17 {
        for x in 1..33 {
            for y in 1..65 {
                data[y + 66 * (x + 34 * z)] = if z % 4 == 0 {
                    0
                } else if x % 3 == 0 {
                    5
                } else {
                    1
                };
            }
        }
    }
    check(size, &data);
    for y in [1, 15, 16, 32, 63, 64] {
        data[y + 66 * (16 + 34 * 9)] = 2;
        data[y + 66 * (17 + 34 * 9)] = 3;
    }
    check(size, &data);
}

#[test]
fn transparent_padding_is_classified_by_alpha_not_by_raw_value() {
    check([4, 3, 4], &[4; 48]);
    let mut raw = [4; 48];
    raw[16] = 1;
    raw[19] = 5;
    check([4, 3, 4], &raw);
    let mut surfaces = [CubesArrays::new(), CubesArrays::new()];
    build_packed_cubes(&mut surfaces, &raw, [4, 3, 4], colour);
    assert_eq!(surfaces[0].triangle_count(), 20);
}
