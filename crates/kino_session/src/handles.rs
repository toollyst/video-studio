/// Something in a picture that a hand can take: a spot, or a straight line between two.
#[derive(Clone, Copy, Debug)]
pub struct Grip {
    /// Whatever has a smaller one is taken first, also when something else is nearer.
    pub rank: u8,
    /// Both ends as points of the picture, from (0, 0) at the top left to (1, 1), and how far
    /// ahead of the camera each is. Those of a spot are the same.
    pub ends: [([f64; 2], f64); 2],
}

/// Where a hand is in a picture.
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    /// From (0, 0) at the top left to (1, 1).
    pub point: [f64; 2],
    /// The width of the picture divided by its height.
    pub aspect: f64,
    /// How far it reaches, in heights of the picture.
    pub reach: f64,
}

/// Which of these the hand takes, and how far on its line, from 0 to 1. Of the same rank it is
/// the nearest to the hand, and of those the nearest to the camera.
#[must_use]
pub fn take(all: &[Grip], hand: &Hand) -> Option<(usize, f64)> {
    let near = all.iter().enumerate().filter_map(|(index, grip)| {
        let (off, ahead, part) = nearest(grip, hand);
        (off <= hand.reach).then_some((grip.rank, [off, ahead, part], index))
    });
    let (_, [.., part], index) = near.min_by(|(a, [off, ahead, _], _), (b, other, _)| {
        let near = off.total_cmp(&other[0]).then(ahead.total_cmp(&other[1]));
        a.cmp(b).then(near)
    })?;
    Some((index, part))
}

/// How far from the hand the nearest place of it is, how far ahead that is, and where on it.
fn nearest(grip: &Grip, hand: &Hand) -> (f64, f64, f64) {
    let [(from, near), (to, far)] = grip.ends;
    let way = |a: [f64; 2], b: [f64; 2]| [(b[0] - a[0]) * hand.aspect, b[1] - a[1]];
    let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
    let (line, there) = (way(from, to), way(from, hand.point));
    let long = dot(line, line);
    let seen = if long > 0.0 {
        (dot(there, line) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let off = [0, 1].map(|i| there[i] - line[i] * seen);
    // What is farther away looks shorter, so the middle of the picture of a line is not that of
    // the line.
    let ahead = 1.0 / ((1.0 - seen) / near + seen / far);
    (kino_math::sqrt(dot(off, off)), ahead, seen * ahead / far)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(rank: u8, from: [f64; 3], to: [f64; 3]) -> Grip {
        let ends = [from, to].map(|[x, y, ahead]| ([x, y], ahead));
        Grip { rank, ends }
    }

    #[test]
    fn the_first_rank_comes_first_then_the_hand_and_then_the_camera() {
        let spot = |rank, x, ahead| line(rank, [x, 0.5, ahead], [x, 0.5, ahead]);
        let near = [spot(1, 0.5, 9.0), spot(1, 0.505, 9.0), spot(1, 0.505, 3.0)];
        let long = line(2, [0.2, 0.5, 4.0], [0.8, 0.5, 4.0]);
        let all = [&near[..], &[long, spot(0, 0.51, 9.0)]].concat();
        // Sideways a picture is twice as long as it is high.
        for (x, reach, expected) in [
            (0.5, 0.03, Some(4)),
            (0.5, 0.012, Some(0)),
            (0.504, 0.005, Some(2)),
            (0.807, 0.012, None),
            (0.805, 0.012, Some(3)),
        ] {
            let (point, aspect) = ([x, 0.5], 2.0);
            let hand = Hand {
                point,
                aspect,
                reach,
            };
            assert_eq!(take(&all, &hand).map(|(index, _)| index), expected, "{x}");
        }
    }

    #[test]
    fn a_place_on_a_line_that_goes_away_is_the_one_that_is_seen_there() {
        // From 1 m to 9 m ahead, one meter to the right: the middle is 5 m ahead.
        let grip = line(0, [1.0, 0.5, 1.0], [0.5 + 0.5 / 9.0, 0.5, 9.0]);
        let hand = Hand {
            point: [0.6, 0.51],
            aspect: 1.5,
            reach: 0.02,
        };
        let (_, part) = take(&[grip], &hand).unwrap();
        assert!((part - 0.5).abs() < 1e-12, "{part}");
        let still = Grip {
            ends: [grip.ends[0]; 2],
            ..grip
        };
        assert_eq!(nearest(&still, &hand).2, 0.0);
    }
}
