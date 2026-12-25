// Random shapes with everything in them. Not a test itself: two programs include it.

/// Any numbers will do, as long as they jump around and are the same each time.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let x = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }
    fn below(&mut self, most: u64) -> u64 {
        self.next() % most.max(1)
    }
    /// From 0 to 1.
    fn part(&mut self) -> f64 {
        self.below(1 << 53) as f64 / (1_u64 << 53) as f64
    }
    /// Any number at all that is one.
    fn any(&mut self) -> f32 {
        let any = f32::from_bits(self.next() as u32);
        if any.is_finite() { any } else { -0.0 }
    }
    fn list<T>(&mut self, count: usize, one: impl Fn(&mut Self) -> T) -> Vec<T> {
        (0..count).map(|_| one(self)).collect()
    }
    fn name(&mut self) -> String {
        ["", "main", "UVMap", "눈", "a\n\u{1b}b", "Body_01"][self.below(6) as usize].into()
    }
    fn names(&mut self) -> Vec<String> {
        let count = self.below(4) as usize;
        self.list(count, Self::name)
    }
    #[allow(dead_code)]
    fn mixed(&mut self, count: usize) -> Vec<usize> {
        let mut all: Vec<usize> = (0..count).collect();
        for at in (1..count).rev() {
            all.swap(at, self.below(at as u64 + 1) as usize);
        }
        all
    }
}

fn some_model(seed: u64) -> Model {
    let mut dice = Dice(seed);
    let mut model = Model::default();
    let any = dice.below(3) == 0;
    // Each face around a place of its own, some with dents, and some with points of others.
    for _ in 0..1 + dice.below(40) {
        let most = [1, 2, 3, 10][dice.below(4) as usize];
        let count = 3 + dice.below(most);
        let begin = model.points.len() as u64;
        for at in 0..count {
            let far = [1.0, 0.2 + dice.part()][dice.below(2) as usize];
            let turn = std::f64::consts::TAU * at as f64 / count as f64;
            let place = [
                far * kino_math::cos(turn),
                0.1 * dice.part(),
                -far * kino_math::sin(turn),
            ];
            let place = place.map(|x| (x + begin as f64) as f32);
            model.points.push(if any {
                [0; 3].map(|_| dice.any())
            } else {
                place
            });
            let shared = dice.below(3) == 0;
            let point = if shared {
                dice.below(begin + at + 1)
            } else {
                begin + at
            };
            model.corners.push(point as u32);
        }
        model.sizes.push(count as u32);
    }
    let (points, corners, faces) = (model.points.len(), model.corners.len(), model.sizes.len());
    for at in 0..corners - 1 {
        let ends = [model.corners[at], model.corners[at + 1]];
        let ends = [ends[0].min(ends[1]), ends[0].max(ends[1])];
        let new = model.edges.iter().all(|edge| edge.points != ends);
        if dice.below(3) == 0 && ends[0] != ends[1] && new {
            model.edges.push(Edge {
                points: ends,
                crease: [0.0, 10.0, (dice.part() * 10.0) as f32][dice.below(3) as usize],
                mark: dice.below(8) as u8,
            });
        }
    }
    for _ in 0..dice.below(4) {
        let (name, at) = (
            dice.name(),
            dice.list(corners, |dice| [dice.any(), dice.any()]),
        );
        model.uvs.push(Uv { name, at });
    }
    if dice.below(2) == 0 {
        model.normals = dice.list(corners, |dice| [0; 3].map(|_| dice.any()));
    }
    for _ in 0..dice.below(3) {
        let at = dice.list(corners, |dice| [0; 4].map(|_| dice.any()));
        let (name, space) = (dice.name(), ["", "srgb"][dice.below(2) as usize].into());
        model.colors.push(Colors { name, space, at });
    }
    for _ in 0..dice.below(3) {
        let (name, names) = (dice.name(), dice.names());
        let of = dice.list(faces, |dice| dice.below(names.len() as u64 + 1) as u32);
        model.groups.push(Groups { name, names, of });
    }
    if dice.below(2) == 0 {
        model.parts = dice.names();
        let count = model.parts.len() as u64 + 1;
        model.part = dice.list(faces, |dice| dice.below(count) as u32);
    }
    if dice.below(2) == 0 {
        let names = dice.list(9, |dice| dice.name());
        let counts = dice.list(points, |dice| dice.below(10) as u32);
        let all = counts.iter().sum::<u32>() as usize;
        let bone = dice.list(all, |dice| dice.below(9) as u32);
        let weight = dice.list(all, Dice::any);
        model.bones = Bones {
            names,
            counts,
            bone,
            weight,
        };
    }
    for _ in 0..dice.below(3) {
        let moved: Vec<u32> = (0..points as u32).filter(|_| dice.below(4) == 0).collect();
        let by = dice.list(moved.len(), |dice| [0; 3].map(|_| dice.any()));
        let name = dice.name();
        model.moved.push(Moved {
            name,
            points: moved,
            by,
        });
    }
    for _ in 0..dice.below(3) {
        let (of, sort) = (dice.below(5) as u8, 1 + dice.below(3) as u8);
        let wide = 1 + dice.below(5) as u16;
        let rows = [
            dice.below(9) as usize,
            points,
            faces,
            corners,
            model.edges.len(),
        ][of as usize];
        let count = rows * usize::from(wide) * if sort == 1 { 1 } else { 4 };
        model.others.push(Column {
            bytes: dice.list(count, |dice| dice.next() as u8),
            what: "not known here".into(),
            name: dice.name(),
            note: dice.name(),
            of,
            sort,
            wide,
        });
    }
    model
}
