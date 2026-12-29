use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

use kino_math::{Quat, cos, dot, length, sin, unit};

use super::*;
use crate::split::side;

include!("../tests/memory/random.rs");

/// The bytes, which say more than `==`: also whether a zero has a sign.
fn bytes(model: &Model) -> Vec<u8> {
    model.write().unwrap()
}

#[test]
fn ten_thousand_shapes_are_read_as_they_were_written() {
    let (mut three, mut others) = (0, 0);
    for seed in 0..10_000 {
        let model = some_model(seed);
        let file = bytes(&model);
        let again = Model::read(&file).unwrap_or_else(|why| panic!("{seed}: {why}"));
        assert_eq!(again, model, "{seed}");
        assert_eq!(bytes(&again), file, "{seed}");
        three += usize::from(model.uvs.len() == 3);
        others += model.others.len();
        let all = pieces(&file).unwrap();
        assert_eq!(
            all.iter().map(ExactSizeIterator::len).sum::<usize>(),
            file.len()
        );
    }
    assert!(three > 2000 && others > 2000, "{three} {others}");
    assert_eq!(Model::read(&bytes(&Model::default())), Ok(Model::default()));
}

#[test]
fn everything_that_is_drawn_knows_where_it_is_from() {
    let bits = |x: [f32; 3]| x.map(f32::to_bits);
    let right = |model: &Model, drawn: &Drawn, uv: usize, seed: u64| {
        let normals = model.corner_normals();
        let begins = model.sizes.iter().scan(0, |at, size| {
            *at += *size as usize;
            Some(*at - *size as usize)
        });
        let begins: Vec<usize> = begins.collect();
        let mesh = &drawn.mesh;
        for (point, from) in mesh.points.iter().zip(&drawn.points) {
            assert_eq!(bits(*point), bits(model.points[*from as usize]), "{seed}");
        }
        assert_eq!(mesh.triangles.len(), model.triangles(), "{seed}");
        let from = drawn.faces.iter().zip(&drawn.corners);
        for (triangle, (face, corners)) in mesh.triangles.iter().zip(from) {
            for (point, corner) in triangle.iter().zip(corners) {
                assert!(*corner < model.sizes[*face as usize], "{seed}");
                let (point, at) = (*point as usize, begins[*face as usize] + *corner as usize);
                assert_eq!(drawn.points[point], model.corners[at], "{seed}");
                assert_eq!(bits(mesh.normals[point]), bits(normals[at]), "{seed}");
                let uv = model.uvs.get(uv).map_or([0.0; 2], |uv| uv.at[at]);
                assert_eq!(
                    mesh.uvs[point].map(f32::to_bits),
                    uv.map(f32::to_bits),
                    "{seed}"
                );
            }
        }
    };
    for seed in 0..10_000 {
        let (model, mut dice) = (some_model(seed), Dice(seed));
        let uv = dice.below(3) as usize;
        let drawn = model.draw(uv);
        right(&model, &drawn, uv, seed);
        // As somebody would who puts it into an order that a card likes better.
        let points = dice.mixed(drawn.points.len());
        let triangles = dice.mixed(drawn.faces.len());
        let mut now = vec![0; points.len()];
        points
            .iter()
            .enumerate()
            .for_each(|(to, from)| now[*from] = to as u32);
        let mesh = &drawn.mesh;
        let other = Drawn {
            mesh: Mesh {
                points: points.iter().map(|at| mesh.points[*at]).collect(),
                normals: points.iter().map(|at| mesh.normals[*at]).collect(),
                uvs: points.iter().map(|at| mesh.uvs[*at]).collect(),
                triangles: triangles
                    .iter()
                    .map(|at| mesh.triangles[*at].map(|point| now[point as usize]))
                    .collect(),
                closed: mesh.closed,
            },
            points: points.iter().map(|at| drawn.points[*at]).collect(),
            faces: triangles.iter().map(|at| drawn.faces[*at]).collect(),
            corners: triangles.iter().map(|at| drawn.corners[*at]).collect(),
        };
        right(&model, &other, uv, seed);
    }
}

type Flat = Vec<[f64; 2]>;

/// A face that does not cross itself: like a star, a comb or a spiral, or without a dent. Some
/// corners are in the middle of a straight edge.
fn some_face(dice: &mut Dice) -> Flat {
    let most = if dice.below(4) == 0 { 198 } else { 12 };
    let count = 3 + dice.below(most) as usize;
    let turn = |at: usize| 2.0 * PI * at as f64 / count as f64;
    let round = |at: usize, far: f64| [far * cos(turn(at)), far * sin(turn(at))];
    let mut face: Flat = match dice.below(6) {
        0..3 => (0..count).map(|at| round(at, 1.0)).collect(),
        3 => (0..count)
            .map(|at| round(at, 0.1 + 0.9 * dice.part()))
            .collect(),
        4 => {
            let teeth = (count / 4).max(1);
            let tooth = |at: usize| {
                let (x, long) = (at as f64, 0.2 + 0.8 * dice.part());
                [[x, 0.0], [x + 0.4, 0.0], [x + 0.5, long], [x + 0.9, long]]
            };
            let mut comb: Flat = (0..teeth).flat_map(tooth).collect();
            comb.extend([[teeth as f64, 1.5], [0.0, 1.5]]);
            comb.iter()
                .map(|[x, y]| [x / teeth as f64, y / 2.0])
                .collect()
        }
        _ => {
            let half = count.div_ceil(2).max(2);
            let arm = |at: usize, wide: f64| {
                let (turn, far) = (0.35 * at as f64, 1.0 + 0.1 * at as f64 + wide);
                [far * cos(turn), far * sin(turn)]
            };
            let back = (0..half).rev().map(|at| arm(at, 0.0));
            (0..half).map(|at| arm(at, 0.3)).chain(back).collect()
        }
    };
    if dice.below(3) == 0 && face.len() < 200 {
        let at = dice.below(face.len() as u64) as usize;
        let (a, b) = (face[at], face[(at + 1) % face.len()]);
        face.insert(at + 1, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
    }
    face
}

/// The way around some squares of a grid, like a wall with doors: many corners are exactly in line.
fn grid_face(dice: &mut Dice) -> Vec<[f32; 3]> {
    let corners = [[0, 0], [1, 0], [1, 1], [0, 1]];
    let sides = [[0, -1], [1, 0], [0, 1], [-1, 0]];
    let add = |a: [i32; 2], b: [i32; 2]| [a[0] + b[0], a[1] + b[1]];
    let mut squares = vec![[0, 0]];
    for _ in 0..dice.below(30) {
        let from = squares[dice.below(squares.len() as u64) as usize];
        squares.push(add(from, sides[dice.below(4) as usize]));
    }
    let mut edges = BTreeSet::new();
    for at in &squares {
        let open = (0..4).filter(|side| !squares.contains(&add(*at, sides[*side])));
        edges.extend(open.map(|side| [side, (side + 1) % 4].map(|i| add(*at, corners[i]))));
    }
    let after: BTreeMap<_, _> = edges.iter().map(|[a, b]| (*a, *b)).collect();
    if after.len() < edges.len() {
        return grid_face(dice); // Two squares only share a corner, so it would touch itself.
    }
    let first = edges.first().unwrap()[0];
    let on = |at: &[i32; 2]| Some(after[at]).filter(|at| *at != first);
    let face = std::iter::successors(Some(first), on);
    let mut face: Vec<_> = face.map(|[x, y]| [x as f32, y as f32, 2.0]).collect();
    let (begin, axis) = (dice.below(face.len() as u64), dice.below(3));
    face.rotate_left(begin as usize);
    face.iter_mut().for_each(|p| p.rotate_left(axis as usize));
    face
}

/// The axes that are left when a face is seen along the one that it faces most.
fn seen(points: &[[f32; 3]]) -> Vec<[f32; 2]> {
    let all: Vec<u32> = (0..points.len() as u32).collect();
    let front = crate::split::across(points, &all);
    let sizes = front.map(f64::abs);
    let larger = |one: usize, two: usize| if sizes[two] > sizes[one] { two } else { one };
    let along = (0..3).fold(0, larger);
    let (u, v) = ((along + 1) % 3, (along + 2) % 3);
    let turned = front[along] < 0.0;
    let flat = |p: &[f32; 3]| if turned { [p[v], p[u]] } else { [p[u], p[v]] };
    points.iter().map(flat).collect()
}

/// Whether no two edges touch but those beside each other in their corner. Never wrong.
fn is_simple(flat: &[[f32; 2]]) -> bool {
    let count = flat.len();
    let edge = |at: usize| (flat[at], flat[(at + 1) % count]);
    let within = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| {
        side(a, b, p) == Ordering::Equal
            && (0..2).all(|i| a[i].min(b[i]) <= p[i] && p[i] <= a[i].max(b[i]))
    };
    (0..count).all(|one| {
        let (a, b) = edge(one);
        a != b
            && (one + 1..count).all(|two| {
                let (c, d) = edge(two);
                if two == one + 1 {
                    return !within(a, b, d) && !within(c, d, a);
                }
                if (two + 1) % count == one {
                    return !within(a, b, c) && !within(c, d, b);
                }
                let apart = side(a, b, c) == side(a, b, d) || side(c, d, a) == side(c, d, b);
                let touch =
                    within(a, b, c) || within(a, b, d) || within(c, d, a) || within(c, d, b);
                apart && !touch
            })
    })
}

#[test]
fn ten_thousand_faces_are_split_without_a_gap_or_a_fold() {
    let (mut dice, mut done, mut thrown, mut dented) = (Dice(5), 0, 0, 0);
    while done < 10_000 {
        let face = some_face(&mut dice);
        let size = kino_math::pow(10.0, dice.part() * 6.0 - 3.0);
        let axis = [0; 3].map(|_| dice.part() - 0.5);
        let turn = Quat::about(axis, dice.part() * 7.0).unwrap();
        let place = |[x, y]: &[f64; 2]| turn.turn([x * size, y * size, 0.0]).map(|x| x as f32);
        let mut points: Vec<[f32; 3]> = face.iter().map(place).collect();
        if done % 4 == 0 {
            points = grid_face(&mut dice);
        }
        let flat = seen(&points);
        if !is_simple(&flat) {
            thrown += 1;
            continue;
        }
        done += 1;
        let count = flat.len();
        let all: Vec<u32> = (0..count as u32).collect();
        let triangles = split(&points, &all);
        assert_eq!(triangles.len(), count - 2);
        // From the first corner, so that what is compared is not lost in the numbers.
        let from = |p: [f32; 2]| [0, 1].map(|i| f64::from(p[i]) - f64::from(flat[0][i]));
        let area = |[a, b, c]: [[f32; 2]; 3]| {
            let ([a, b, c], x) = ([a, b, c].map(from), |a: [f64; 2], b: [f64; 2]| {
                a[0] * b[1] - a[1] * b[0]
            });
            x(a, b) + x(b, c) + x(c, a)
        };
        let (mut sum, mut used) = (0.0, vec![false; count]);
        for triangle in &triangles {
            let [a, b, c] = triangle.map(|at| flat[at as usize]);
            // Only one with four corners is cut where it always is, even if a half has no area.
            let least = [Ordering::Greater, Ordering::Equal][usize::from(count == 4)];
            assert!(side(a, b, c) >= least, "{done}: {triangle:?} of {flat:?}");
            sum += area([a, b, c]).abs();
            triangle.iter().for_each(|at| used[*at as usize] = true);
        }
        let whole = (0..count).map(|at| area([flat[0], flat[at], flat[(at + 1) % count]]));
        let whole: f64 = whole.sum();
        assert!((sum / whole - 1.0).abs() <= 1e-9, "{done}: {sum} {whole}");
        assert!(used.iter().all(|used| *used), "{done}");
        let turns =
            (0..count).map(|at| side(flat[at], flat[(at + 1) % count], flat[(at + 2) % count]));
        dented += usize::from(turns.into_iter().any(|turn| turn == Ordering::Less));
    }
    assert!(thrown < 1000 && dented > 4000, "{thrown} {dented}");
}

#[test]
fn a_side_is_right_where_rounding_makes_it_wrong() {
    // The last point is above the line by less than a number of this size can say.
    let (a, b) = ([-1.0, -1.0], [16_777_216.0, 16_777_216.0]);
    let (on, above) = ([1e-30, 1e-30], [1e-30, 1.1e-30]);
    let usual = |c: [f32; 2]| {
        let from = |p: [f32; 2]| p.map(|x| f64::from(x) + 1.0);
        let (b, c) = (from(b), from(c));
        b[0] * c[1] - b[1] * c[0]
    };
    assert_eq!((usual(on), usual(above)), (0.0, 0.0));
    assert_eq!(side(a, b, on), Ordering::Equal);
    for (a, b, c) in [(a, b, above), (b, above, a), (above, a, b)] {
        assert_eq!(side(a, b, c), Ordering::Greater);
        assert_eq!(side(b, a, c), Ordering::Less);
    }
}

#[test]
fn a_face_that_crosses_itself_is_split_into_as_many() {
    let mut dice = Dice(7);
    let mut faces: Vec<Vec<[f32; 3]>> = (0..10_000)
        .map(|_| {
            let count = 3 + dice.below(48);
            // Some have the same corners more than once.
            let size = [1.0, 4.0, 1e30][dice.below(3) as usize];
            let mut number = || match size {
                4.0 => dice.below(4) as f32,
                size => ((dice.part() - 0.5) * size) as f32,
            };
            (0..count).map(|_| [number(), number(), number()]).collect()
        })
        .collect();
    faces.push(vec![[1.0; 3]; 40]);
    faces.push((0..40).map(|x| [x as f32, 2.0 * x as f32, 0.0]).collect());
    for points in faces {
        let all: Vec<u32> = (0..points.len() as u32).collect();
        let triangles = split(&points, &all);
        assert_eq!(triangles.len(), points.len() - 2);
        assert!(triangles.iter().flatten().all(|at| all.contains(at)));
    }
    assert!(split(&[[0.0; 3]], &[0, 0]).is_empty());
}

#[test]
fn a_point_that_moves_changes_one_piece() {
    let mut dice = Dice(6);
    let wide = 447;
    let mut model = Model::default();
    let (across, count) = (wide + 1, wide * wide);
    let points = (0..across * across).map(|at| [(at % across) as f32, 0.0, (at / across) as f32]);
    model.points = points.collect();
    for at in 0..count {
        let at = at / wide * across + at % wide;
        model.sizes.push(4);
        let corners = [at, at + across, at + across + 1, at + 1];
        model.corners.extend(corners.map(|at| at as u32));
    }
    for name in ["one", "two", "three"] {
        let at = model
            .corners
            .iter()
            .map(|_| [dice.part() as f32; 2])
            .collect();
        let name = name.into();
        model.uvs.push(Uv { name, at });
    }
    let file = bytes(&model);
    let all = pieces(&file).unwrap();
    let fits = |len: usize| len <= 256 << 10 && len.is_multiple_of(4);
    assert!(all.iter().all(|piece| fits(piece.len())));
    for _ in 0..100 {
        let at = dice.below(model.points.len() as u64) as usize;
        let was = model.points[at];
        model.points[at] = [0; 3].map(|_| dice.part() as f32);
        let now = bytes(&model);
        assert_eq!(pieces(&now).unwrap(), all);
        let pairs = all.iter().map(|at| (&now[at.clone()], &file[at.clone()]));
        assert_eq!(pairs.filter(|(now, before)| now != before).count(), 1);
        model.points[at] = was;
    }
}

fn wide(x: [f32; 3]) -> [f64; 3] {
    x.map(f64::from)
}

/// The largest angle between two lists of directions, in degrees.
fn apart(a: &[[f32; 3]], b: &[[f32; 3]]) -> f64 {
    assert_eq!(a.len(), b.len());
    let angles = a.iter().zip(b).map(|(a, b)| {
        let (a, b) = (wide(*a), wide(*b));
        kino_math::atan2(length(kino_math::cross(a, b)), dot(a, b)).to_degrees()
    });
    angles.fold(0.0, f64::max)
}

#[test]
fn the_light_breaks_where_an_edge_is_hard() {
    let mut block = Model::block([1.0, 2.0, 3.0]);
    let normals = block.corner_normals().into_owned();
    let flat = block.faces().flat_map(|face| [block.face_normal(face); 4]);
    assert_eq!(normals, flat.collect::<Vec<_>>());
    assert!(
        normals
            .iter()
            .all(|x| x.iter().map(|x| x.abs()).sum::<f32>() == 1.0)
    );
    // Without them all three sides of a corner are one surface.
    block.edges.clear();
    let around = |at: &u32| unit(wide(block.points[*at as usize]).map(f64::signum)).unwrap();
    let around: Vec<_> = block
        .corners
        .iter()
        .map(|at| around(at).map(|x| x as f32))
        .collect();
    assert!(apart(&block.corner_normals(), &around) < 1e-4);

    let mut ball = Model::ball(2.0, 64, 32);
    let exact = std::mem::take(&mut ball.normals);
    assert!(apart(&ball.corner_normals(), &exact) < 2.0);

    // An open book.
    let mut book = Model {
        points: vec![
            [0., 0., 0.],
            [0., 0., 1.],
            [1., 1., 1.],
            [1., 1., 0.],
            [-1., 1., 1.],
            [-1., 1., 0.],
        ],
        sizes: vec![4, 4],
        corners: vec![0, 1, 2, 3, 0, 5, 4, 1],
        ..Model::default()
    };
    let normals = book.corner_normals().into_owned();
    assert_eq!([normals[0], normals[1]], [[0.0, 1.0, 0.0]; 2]);
    assert_eq!([normals[4], normals[7]], [[0.0, 1.0, 0.0]; 2]);
    assert_ne!(normals[2], normals[6]);
    assert_eq!(book.draw(0).mesh.points.len(), 6);
    book.edges = vec![Edge {
        points: [0, 1],
        mark: HARD | SEAM,
        crease: 0.0,
    }];
    let normals = book.corner_normals().into_owned();
    let (one, two) = (normals[2], normals[6]);
    assert_eq!(normals, [one, one, one, one, two, two, two, two]);
    assert_eq!(book.draw(0).mesh.points.len(), 8);
    // A face the wrong way round does not go on in the other one.
    book.edges.clear();
    book.corners[4..].reverse();
    let normals = book.corner_normals().into_owned();
    assert_eq!(normals[0], one);
}

#[test]
fn shapes_have_their_size_and_so_have_parts() {
    let mut block = Model::block([1.0, 2.0, 3.0]);
    assert_eq!(block.bounds(), Some([[-0.5, -1.0, -1.5], [0.5, 1.0, 1.5]]));
    assert_eq!(Model::default().bounds(), None);
    assert_eq!(
        (block.points.len(), block.edges.len(), block.triangles()),
        (8, 12, 12)
    );
    block.parts = ["right", "none", "top"].map(String::from).to_vec();
    block.part = vec![1, 0, 3, 0, 0, 0];
    let right = Some([[0.5, -1.0, -1.5], [0.5, 1.0, 1.5]]);
    let top = Some([[-0.5, 1.0, -1.5], [0.5, 1.0, 1.5]]);
    assert_eq!(block.part_bounds(), [right, None, top]);
    let ball = Model::ball(1.0, 64, 32);
    assert_eq!(
        (ball.points.len(), ball.sizes.len(), ball.triangles()),
        (1986, 2048, 3968)
    );
    for shape in [&block, &ball, &Model::plane([1.0, 2.0])] {
        shape.check().unwrap();
    }
}

#[test]
fn what_has_no_meaning_is_named_with_its_place() {
    type Change<'a> = &'a dyn Fn(&mut Model);
    let says = |change: Change| {
        let mut model = Model::block([1.0; 3]);
        change(&mut model);
        assert_eq!(model.write().unwrap_err(), model.check().unwrap_err());
        model.check().unwrap_err().to_string()
    };
    let moved = |points: Vec<u32>| Moved {
        name: "smile".into(),
        by: vec![[0.0; 3]; points.len()],
        points,
    };
    let other = |what: &str, of, sort, wide, bytes: usize| Column {
        what: what.into(),
        bytes: vec![1; bytes],
        of,
        sort,
        wide,
        ..Column::default()
    };
    let cases: [(&str, Change); 19] = [
        ("point 3: ", &|is| is.points[3][1] = f32::NAN),
        ("size 1: ", &|is| is.sizes[1] = 2),
        ("corner: ", &|is| is.sizes[1] = 5),
        ("corner 7: ", &|is| is.corners[7] = 8),
        ("edge 2: ", &|is| is.edges[2].points = [4, 0]),
        ("edge 2: ", &|is| is.edges[2].points = [4, 9]),
        ("edge 11: ", &|is| is.edges[0] = is.edges[11]),
        ("crease 5: ", &|is| is.edges[5].crease = 10.5),
        ("uv \"uv\": ", &|is| _ = is.uvs[0].at.pop()),
        ("uv \"uv\" 9: ", &|is| is.uvs[0].at[9][1] = f32::INFINITY),
        ("normal: ", &|is| is.normals.push([0.0; 3])),
        ("part 4: ", &|is| is.part = vec![0, 0, 0, 0, 1, 0]),
        ("group \"a\\u{1b}\" 0: ", &|is| {
            is.groups.push(Groups {
                name: "a\u{1b}".into(),
                names: vec![],
                of: vec![1; 6],
            });
        }),
        ("bone 0: ", &|is| {
            is.bones.counts = vec![1, 0, 0, 0, 0, 0, 0, 0];
            (is.bones.bone, is.bones.weight) = (vec![0], vec![1.0]);
        }),
        ("moved.point \"smile\" 1: ", &|is| {
            is.moved.push(moved(vec![3, 3]))
        }),
        ("\"new\": ", &|is| is.others.push(other("new", 1, 2, 1, 28))),
        ("\"new\": ", &|is| is.others.push(other("new", 9, 2, 1, 32))),
        ("\"new\": ", &|is| is.others.push(other("new", 0, 4, 1, 7))),
        ("\"uv\": ", &|is| is.others.push(other("uv", 3, 3, 2, 192))),
    ];
    for (begins, change) in cases {
        let said = says(change);
        assert!(said.starts_with(begins), "{said}, not {begins}");
    }

    let file = bytes(&Model::block([1.0; 3]));
    let read = |change: &dyn Fn(&mut Vec<u8>)| {
        let mut file = file.clone();
        change(&mut file);
        Model::read(&file)
    };
    assert_eq!(read(&|file| file[8] = 2), Err(Unreadable::Newer(2)));
    let broken = |change| matches!(read(change), Err(Unreadable::Broken(_)));
    assert!(broken(&|file| file.push(0)) && broken(&|file| _ = file.pop()));
    // The same list twice.
    let twice = read(&|file| {
        let at = file.windows(4).position(|four| four == b"size").unwrap();
        file[at - 4..at + 4].copy_from_slice(b"\x04\0\0\0mark");
    });
    assert!(matches!(twice, Err(Unreadable::Broken(_))));
    // What a file says does not get to a terminal as it is.
    let mut model = Model::default();
    model.others.push(other("n\u{1b}", 0, 1, 1, 3));
    let mut file = bytes(&model);
    *file.last_mut().unwrap() = 1;
    let said = Model::read(&file).unwrap_err().to_string();
    assert!(said.starts_with(r#""n\u{1b}": something"#), "{said}");
}
