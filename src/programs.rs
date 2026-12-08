// Parameter indices 0 and 1 and the original three preset IDs are part of saved sessions.
pub const COUNT: usize = 10;
pub type Values = [f64; COUNT];
pub const MIX: usize = 0;
pub const DECAY: usize = 1;
pub const PRE_DELAY: usize = 2;
pub const EARLY: usize = 3;
pub const LATE: usize = 4;
pub const WIDTH: usize = 5;
pub const BASS_DECAY: usize = 6;
pub const TREBLE_DECAY: usize = 7;
pub const LOW_CUT: usize = 8;
pub const HIGH_CUT: usize = 9;
pub const DEFAULTS: Values = [
    32.0, 100.0, 0.0, 100.0, 100.0, 100.0, 100.0, 100.0, 0.0, 20000.0,
];
pub const MINIMUM: Values = [0.0, 25.0, 0.0, 0.0, 0.0, 0.0, 40.0, 40.0, 0.0, 1000.0];
pub const MAXIMUM: Values = [
    100.0, 300.0, 200.0, 150.0, 150.0, 150.0, 160.0, 160.0, 500.0, 20000.0,
];

pub struct Preset {
    pub id: &'static str,
    pub space: usize,
    pub values: Values,
}
pub const PRESETS: &[Preset] = &[
    Preset {
        id: "estudio_cercano",
        space: 0,
        values: DEFAULTS,
    },
    Preset {
        id: "sala_calida",
        space: 1,
        values: DEFAULTS,
    },
    Preset {
        id: "sala_brillante",
        space: 2,
        values: DEFAULTS,
    },
    Preset {
        id: "tracking_room",
        space: 0,
        values: [
            20.0, 76.0, 4.0, 120.0, 65.0, 78.0, 76.0, 82.0, 90.0, 12500.0,
        ],
    },
    Preset {
        id: "live_room",
        space: 3,
        values: [
            27.0, 110.0, 9.0, 114.0, 94.0, 110.0, 95.0, 105.0, 58.0, 16000.0,
        ],
    },
    Preset {
        id: "vocal_booth",
        space: 0,
        values: [16.0, 55.0, 1.0, 75.0, 32.0, 65.0, 67.0, 58.0, 125.0, 8400.0],
    },
    Preset {
        id: "recital_room",
        space: 3,
        values: [
            27.0, 92.0, 6.0, 105.0, 85.0, 96.0, 105.0, 93.0, 48.0, 15600.0,
        ],
    },
    Preset {
        id: "wood_chamber",
        space: 3,
        values: [
            30.0, 128.0, 12.0, 90.0, 114.0, 104.0, 115.0, 76.0, 65.0, 11700.0,
        ],
    },
    Preset {
        id: "stone_chapel",
        space: 4,
        values: [
            34.0, 124.0, 20.0, 107.0, 115.0, 118.0, 110.0, 117.0, 80.0, 16800.0,
        ],
    },
    Preset {
        id: "orchestral_stage",
        space: 2,
        values: [
            25.0, 85.0, 18.0, 118.0, 83.0, 115.0, 92.0, 96.0, 65.0, 17000.0,
        ],
    },
    Preset {
        id: "velvet_hall",
        space: 1,
        values: [
            30.0, 128.0, 25.0, 75.0, 113.0, 110.0, 114.0, 63.0, 92.0, 9500.0,
        ],
    },
    Preset {
        id: "cathedral_nave",
        space: 5,
        values: [
            38.0, 135.0, 36.0, 78.0, 125.0, 123.0, 124.0, 91.0, 100.0, 13300.0,
        ],
    },
];
