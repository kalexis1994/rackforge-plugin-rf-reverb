// Lengths in metres, times in seconds. Both halls share their middle-band target.
pub struct Room {
    pub id: &'static str,
    size: [f32; 3],
    source_y: f32,
    receiver_y: f32,
    times: [f32; 3],
    delay_scale: f32,
    early: f32,
    late: f32,
}
pub const ROOMS: [Room; 3] = [
    Room {
        id: "estudio_cercano",
        size: [7.0, 8.0, 3.25],
        source_y: 0.37,
        receiver_y: 0.63,
        times: [0.46, 0.40, 0.31],
        delay_scale: 0.39,
        early: 0.34,
        late: 0.21,
    },
    Room {
        id: "sala_calida",
        size: [22.0, 36.0, 13.0],
        source_y: 0.20,
        receiver_y: 0.52,
        times: [2.55, 2.10, 1.46],
        delay_scale: 1.00,
        early: 0.29,
        late: 0.54,
    },
    Room {
        id: "sala_brillante",
        size: [19.0, 32.0, 11.5],
        source_y: 0.22,
        receiver_y: 0.48,
        times: [2.22, 2.10, 2.00],
        delay_scale: 0.89,
        early: 0.43,
        late: 0.43,
    },
];

struct Ring {
    data: Vec<f32>,
    cursor: usize,
    written: usize,
}
impl Ring {
    fn new(size: usize) -> Self {
        Self {
            data: vec![0.0; size],
            cursor: 0,
            written: 0,
        }
    }
    fn past(&self, age: usize) -> f32 {
        if age > self.written {
            return 0.0;
        }
        let index = if self.cursor >= age {
            self.cursor - age
        } else {
            self.cursor + self.data.len() - age
        };
        self.data[index]
    }
    fn push(&mut self, value: f32) {
        self.data[self.cursor] = value;
        self.cursor += 1;
        if self.cursor == self.data.len() {
            self.cursor = 0;
        }
        self.written = (self.written + 1).min(self.data.len());
    }
    fn reset(&mut self) {
        self.cursor = 0;
        self.written = 0;
    }
}

struct Tap {
    source: usize,
    dest: usize,
    age: usize,
    gain: f32,
}
struct Space {
    returns: Vec<Tap>,
    history: [Ring; 2],
    tank: [Ring; 8],
    // Low-pass states split the feedback into three complementary bands.
    low: [f32; 8],
    upper: [f32; 8],
    gains: [[f32; 3]; 8],
    poles: [f32; 2],
    rate: f32,
    room: &'static Room,
}
const DELAYS_MS: [f32; 8] = [29.7, 37.1, 41.1, 43.7, 53.1, 59.3, 61.7, 71.9];
const OUT_L: [f32; 8] = [1., -1., 1., 1., -1., 1., -1., -1.];
const OUT_R: [f32; 8] = [-1., 1., 1., -1., 1., 1., -1., -1.];
const IN_L: [f32; 8] = [1., 1., -1., 1., -1., -1., 1., -1.];
const IN_R: [f32; 8] = [1., -1., 1., -1., -1., 1., -1., 1.];

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}
impl Space {
    fn new(room: &'static Room, rate: f32, decay: f32) -> Self {
        let [w, depth, _] = room.size;
        let reflectivity = [0.80, 0.82, 0.76, 0.72, 0.66, 0.78];
        let mut returns = Vec::with_capacity(24);
        for source in 0..2 {
            let src = [
                w * 0.48 + (source as f32 - 0.5) * 1.8,
                depth * room.source_y,
                1.2,
            ];
            for dest in 0..2 {
                let mic = [
                    w * 0.53 + (dest as f32 - 0.5) * 0.48,
                    depth * room.receiver_y,
                    1.6,
                ];
                let direct = distance(src, mic);
                for (wall, reflect) in reflectivity.iter().enumerate() {
                    let axis = wall / 2;
                    let mut image = src;
                    image[axis] = if wall % 2 == 0 {
                        -src[axis]
                    } else {
                        2.0 * room.size[axis] - src[axis]
                    };
                    let path = distance(image, mic);
                    let age = ((path - direct) * rate / 343.0).round().max(1.0) as usize;
                    returns.push(Tap {
                        source,
                        dest,
                        age,
                        gain: room.early * reflect * direct / path * 0.45,
                    });
                }
            }
        }
        let max_age = returns.iter().map(|t| t.age).max().unwrap();
        let tank = DELAYS_MS
            .map(|ms| Ring::new((ms * 0.001 * room.delay_scale * rate).round() as usize | 1));
        let mut space = Self {
            returns,
            history: std::array::from_fn(|_| Ring::new(max_age + 1)),
            tank,
            low: [0.; 8],
            upper: [0.; 8],
            gains: [[0.; 3]; 8],
            rate,
            room,
            poles: [290.0_f32, 2200.0].map(|f| 1.0 - (-std::f32::consts::TAU * f / rate).exp()),
        };
        space.set_decay(decay);
        space
    }
    fn set_decay(&mut self, scale: f32) {
        for (i, line) in self.tank.iter().enumerate() {
            let traversal = line.data.len() as f32 / self.rate;
            self.gains[i] = self
                .room
                .times
                .map(|time| 10.0_f32.powf(-3.0 * traversal / (time * scale)));
        }
    }
    fn reset(&mut self) {
        for line in self.history.iter_mut().chain(&mut self.tank) {
            line.reset();
        }
        self.low.fill(0.0);
        self.upper.fill(0.0);
    }
    fn tick(&mut self, input: [f32; 2]) -> [f32; 2] {
        let mut early = [0.; 2];
        for t in &self.returns {
            early[t.dest] += self.history[t.source].past(t.age) * t.gain;
        }
        for (line, sample) in self.history.iter_mut().zip(input) {
            line.push(sample);
        }
        let mut damped = [0.; 8];
        let mut late = [0.; 2];
        for (i, line) in self.tank.iter().enumerate() {
            let x = line.past(line.data.len());
            self.low[i] += self.poles[0] * (x - self.low[i]);
            self.upper[i] += self.poles[1] * (x - self.upper[i]);
            let [bass, mid, high] = self.gains[i];
            damped[i] = high * x + (mid - high) * self.upper[i] + (bass - mid) * self.low[i];
            late[0] += x * OUT_L[i];
            late[1] += x * OUT_R[i];
        }
        let reflection = 0.25 * damped.iter().sum::<f32>();
        for (i, line) in self.tank.iter_mut().enumerate() {
            let excite = (input[0] * IN_L[i] + input[1] * IN_R[i]) * 0.125;
            let next = damped[i] - reflection + excite;
            line.push(if next.abs() < 1e-20 { 0.0 } else { next });
        }
        [
            early[0] + late[0] * self.room.late,
            early[1] + late[1] * self.room.late,
        ]
    }
}

pub struct Engine {
    spaces: [Space; 3],
    selected: usize,
    weights: [f32; 3],
    mix: f32,
    smooth: f32,
}
impl Engine {
    pub fn new(rate: f32, selected: usize, mix: f32, decay: f32) -> Self {
        let mut weights = [0.; 3];
        weights[selected] = 1.;
        Self {
            spaces: std::array::from_fn(|i| Space::new(&ROOMS[i], rate, decay)),
            selected,
            weights,
            mix,
            smooth: 1.0 - (-1.0 / (0.012 * rate)).exp(),
        }
    }
    pub fn select(&mut self, index: usize) {
        self.selected = index;
    }
    pub fn set_decay(&mut self, scale: f32) {
        for space in &mut self.spaces {
            space.set_decay(scale);
        }
    }
    pub fn reset(&mut self, room: usize, mix: f32) {
        self.weights = [0.; 3];
        self.selected = room;
        self.weights[room] = 1.;
        self.mix = mix;
        for space in &mut self.spaces {
            space.reset();
        }
    }
    pub fn tick(&mut self, input: [f32; 2], target_mix: f32) -> [f32; 2] {
        let mut wet = [0.; 2];
        for (i, space) in self.spaces.iter_mut().enumerate() {
            let weight = &mut self.weights[i];
            let target = if i == self.selected { 1.0 } else { 0.0 };
            if *weight == 0.0 && target == 0.0 {
                continue;
            }
            *weight += self.smooth * (target - *weight);
            if target == 0.0 && *weight < 1e-5 {
                *weight = 0.0;
                space.reset();
                continue;
            }
            if target == 1.0 && 1.0 - *weight < 0.0001 {
                *weight = 1.0;
            }
            let tail = space.tick(input);
            for ch in 0..2 {
                wet[ch] += tail[ch] * *weight;
            }
        }
        self.mix += self.smooth * (target_mix - self.mix);
        if (target_mix - self.mix).abs() < 0.0001 {
            self.mix = target_mix;
        }
        std::array::from_fn(|ch| input[ch] * (1.0 - self.mix) + wet[ch] * self.mix)
    }
}
