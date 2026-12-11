use super::{FAN, neighbours, sectors};
use std::f32::consts::PI;

#[test]
fn selected_wallpaper_gets_the_widest_sector_in_the_middle() {
    let out = sectors(5, 40, 3);
    assert_eq!(out.len(), 7, "three neighbours on each side and the selected one");
    assert_eq!(out.last().map(|&(idx, _, _)| idx), Some(5), "the selected one is drawn last");
    let hero = out.last().copied().map(|(_, centre, span)| (centre, span)).unwrap();
    assert!((hero.0 - PI).abs() < 1.0e-6, "the selected sector is centred on the pivot's left");
    assert!(
        out.iter().take(out.len() - 1).all(|&(_, _, span)| span < hero.1),
        "every neighbour is narrower"
    );
}

#[test]
fn sectors_do_not_overlap_and_leave_the_neighbours_equal() {
    let out = sectors(5, 40, 3);
    let mut edges: Vec<(f32, f32)> =
        out.iter().map(|&(_, c, s)| (c - s * 0.5, c + s * 0.5)).collect();
    edges.sort_by(|a, b| a.0.total_cmp(&b.0));
    for pair in edges.windows(2) {
        assert!(pair[0].1 <= pair[1].0 + 1.0e-5, "sectors must not overlap");
        assert!((pair[0].1 - pair[1].0).abs() < 1.0e-5, "neighbours are packed edge to edge");
    }
    let fan = PI * FAN;
    assert!((edges.first().unwrap().0 - (PI - fan * 0.5)).abs() < 1.0e-5);
    assert!((edges.last().unwrap().1 - (PI + fan * 0.5)).abs() < 1.0e-5);
}

#[test]
fn edges_of_the_library_get_no_ghost_neighbours() {
    let out = sectors(0, 4, 3);
    let idx: Vec<usize> = out.iter().map(|&(idx, _, _)| idx).collect();
    assert_eq!(idx, vec![3, 2, 1, 0], "nothing before the first wallpaper");
    let out = sectors(3, 4, 3);
    let idx: Vec<usize> = out.iter().map(|&(idx, _, _)| idx).collect();
    assert_eq!(idx, vec![0, 1, 2, 3], "nothing after the last wallpaper");
}

#[test]
fn neighbour_count_follows_the_visible_items_and_the_library() {
    assert_eq!(neighbours(12, 80), 6);
    assert_eq!(neighbours(4, 80), 2);
    assert_eq!(neighbours(12, 3), 2);
    assert_eq!(neighbours(0, 1), 1);
}

#[test]
fn hero_and_neighbours_fill_the_whole_fan() {
    let out = sectors(2, 8, 1);
    let side = out[0].2;
    let hero = out[1].2;
    assert!(side > 0.0 && hero > side, "the selected sector is wider than a neighbour");
    assert!(((side * 2.0 + hero) - PI * FAN).abs() < 1.0e-5, "the sectors cover the fan exactly");
}
