use crate::programs::*;
// Lengths in metres, times in seconds. Both halls share their middle-band target.
pub struct Room {
    size: [f32; 3],
    source_y: f32,
    receiver_y: f32,
    times: [f32; 3],
    delay_scale: f32,
    early: f32,
    late: f32,
}
const SPACE_COUNT: usize = 6;
const ROOMS: [Room; SPACE_COUNT] = [
    Room {
        size: [7.0, 8.0, 3.25],
        source_y: 0.37,
        receiver_y: 0.63,
        times: [0.46, 0.40, 0.31],
        delay_scale: 0.39,
        early: 0.34,
        late: 0.21,
    },
    Room {
        size: [22.0, 36.0, 13.0],
        source_y: 0.20,
        receiver_y: 0.52,
        times: [2.55, 2.10, 1.46],
        delay_scale: 1.00,
        early: 0.29,
        late: 0.54,
    },
    Room {
        size: [19.0, 32.0, 11.5],
        source_y: 0.22,
        receiver_y: 0.48,
        times: [2.22, 2.10, 2.00],
        delay_scale: 0.89,
        early: 0.43,
        late: 0.43,
    },
    Room {
        size: [11.0, 16.0, 5.5],
        source_y: 0.24,
        receiver_y: 0.58,
        times: [1.28, 1.02, 0.82],
        delay_scale: 0.62,
        early: 0.38,
        late: 0.35,
    },
    Room {
        size: [13.5, 26.0, 12.0],
        source_y: 0.24,
        receiver_y: 0.62,
        times: [2.85, 2.64, 2.20],
        delay_scale: 0.94,
        early: 0.36,
        late: 0.48,
    },
    Room {
        size: [26.0, 64.0, 24.0],
        source_y: 0.18,
        receiver_y: 0.62,
        times: [4.7, 4.2, 3.1],
        delay_scale: 1.42,
        early: 0.29,
        late: 0.55,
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
    fn new(room: &'static Room, rate: f32, values: &Values) -> Self {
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
        space.set_decay(values);
        space
    }
    fn set_decay(&mut self, values: &Values) {
        let scale = values[DECAY] as f32 * 0.01;
        let ratios = [
            values[BASS_DECAY] as f32 * 0.01,
            1.0,
            values[TREBLE_DECAY] as f32 * 0.01,
        ];
        for (i, line) in self.tank.iter().enumerate() {
            let traversal = line.data.len() as f32 / self.rate;
            self.gains[i] = std::array::from_fn(|band| {
                let rt60 = self.room.times[band] * scale * ratios[band];
                10.0_f32.powf(-3.0 * traversal / rt60)
            });
        }
    }
    fn reset(&mut self) {
        for line in self.history.iter_mut().chain(&mut self.tank) {
            line.reset();
        }
        self.low.fill(0.0);
        self.upper.fill(0.0);
    }
    fn tick(&mut self, input: [f32; 2], early_level: f32, late_level: f32) -> [f32; 2] {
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
            early[0] * early_level + late[0] * self.room.late * late_level,
            early[1] * early_level + late[1] * self.room.late * late_level,
        ]
    }
}

#[derive(Clone, Copy)]
struct ReturnSettings {
    mix: f32,
    early: f32,
    late: f32,
    width: f32,
    delay_samples: f32,
    // Low cut subtracts a low-pass. High cut is a low-pass in series.
    low_coeff: f32,
    high_coeff: f32,
}
impl ReturnSettings {
    fn new(values: &Values, rate: f32) -> Self {
        let pole = |hz: f64| 1.0 - (-std::f32::consts::TAU * hz as f32 / rate).exp();
        Self {
            mix: values[MIX] as f32 / 100.0,
            early: values[EARLY] as f32 / 100.0,
            late: values[LATE] as f32 / 100.0,
            width: values[WIDTH] as f32 / 100.0,
            delay_samples: values[PRE_DELAY] as f32 * 0.001 * rate,
            low_coeff: pole(values[LOW_CUT]),
            high_coeff: if values[HIGH_CUT] >= (rate as f64 * 0.5).min(MAXIMUM[HIGH_CUT]) {
                1.0
            } else {
                pole(values[HIGH_CUT])
            },
        }
    }
    fn follow(&mut self, target: &Self, speed: f32) {
        fn smooth(value: &mut f32, goal: f32, speed: f32) {
            if *value != goal {
                let next = *value + speed * (goal - *value);
                *value = if (goal - next).abs() < 1e-6 || next == *value {
                    goal
                } else {
                    next
                };
            }
        }
        smooth(&mut self.mix, target.mix, speed);
        smooth(&mut self.early, target.early, speed);
        smooth(&mut self.late, target.late, speed);
        smooth(&mut self.width, target.width, speed);
        smooth(&mut self.delay_samples, target.delay_samples, speed);
        smooth(&mut self.low_coeff, target.low_coeff, speed);
        smooth(&mut self.high_coeff, target.high_coeff, speed);
    }
}

pub struct Engine {
    spaces: [Space; SPACE_COUNT],
    selected: usize,
    weights: [f32; SPACE_COUNT],
    rate: f32,
    smooth: f32,
    current: ReturnSettings,
    target: ReturnSettings,
    pre_delay: [Ring; 2],
    low: [f32; 2],
    high: [f32; 2],
}
impl Engine {
    pub fn new(rate: f32, selected: usize, values: &Values) -> Self {
        let mut weights = [0.; SPACE_COUNT];
        weights[selected] = 1.;
        let target = ReturnSettings::new(values, rate);
        Self {
            spaces: std::array::from_fn(|i| Space::new(&ROOMS[i], rate, values)),
            selected,
            weights,
            rate,
            target,
            current: target,
            smooth: 1.0 - (-1.0 / (0.012 * rate)).exp(),
            pre_delay: std::array::from_fn(|_| {
                Ring::new((MAXIMUM[PRE_DELAY] as f32 * 0.001 * rate).ceil() as usize + 2)
            }),
            low: [0.; 2],
            high: [0.; 2],
        }
    }
    pub fn configure(&mut self, space: usize, old: &Values, values: &Values) {
        if space != self.selected
            || [DECAY, BASS_DECAY, TREBLE_DECAY]
                .iter()
                .any(|&i| old[i] != values[i])
        {
            self.spaces[space].set_decay(values);
        }
        self.selected = space;
        self.target = ReturnSettings::new(values, self.rate);
    }
    pub fn reset(&mut self) {
        self.weights.fill(0.);
        self.weights[self.selected] = 1.;
        self.current = self.target;
        for space in &mut self.spaces {
            space.reset();
        }
        for line in &mut self.pre_delay {
            line.reset();
        }
        self.low.fill(0.);
        self.high.fill(0.);
    }
    pub fn tick(&mut self, input: [f32; 2]) -> [f32; 2] {
        self.current.follow(&self.target, self.smooth);
        let settings = self.current;
        let delay = settings.delay_samples;
        let delayed = std::array::from_fn(|ch| {
            let line = &mut self.pre_delay[ch];
            let sample = if delay == 0.0 {
                input[ch]
            } else {
                let age = delay as usize;
                let recent = if age == 0 { input[ch] } else { line.past(age) };
                recent + (delay - age as f32) * (line.past(age + 1) - recent)
            };
            line.push(input[ch]);
            sample
        });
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
            let tail = space.tick(delayed, settings.early, settings.late);
            for ch in 0..2 {
                wet[ch] += tail[ch] * *weight;
            }
        }
        for (ch, x) in wet.iter_mut().enumerate() {
            if settings.low_coeff > 0.0 {
                // Fade the subtraction to zero near bypass, even with DC in the history.
                self.low[ch] += settings.low_coeff * (*x - self.low[ch]);
                *x -= self.low[ch] * (settings.low_coeff * self.rate).min(1.0);
            } else {
                self.low[ch] = 0.0;
            }
            if settings.high_coeff < 1.0 {
                self.high[ch] += settings.high_coeff * (*x - self.high[ch]);
                *x = self.high[ch];
            } else {
                self.high[ch] = *x;
            }
        }
        if settings.width != 1.0 {
            let mid = (wet[0] + wet[1]) * 0.5;
            let side = (wet[0] - wet[1]) * 0.5 * settings.width;
            wet = [mid + side, mid - side];
        }
        std::array::from_fn(|ch| input[ch] * (1.0 - settings.mix) + wet[ch] * settings.mix)
    }
}
