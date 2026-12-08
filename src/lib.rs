mod room;
use rackforge_plugin_sdk::{MidiEvent, ParameterEvent, Processor, export_processor};
use room::{Engine, ROOMS};

const FACTORY_MIX: f64 = 32.0;

struct Reverb {
    engine: Option<Engine>,
    room: usize,
    mix: f64,
    decay: f64,
}

impl Default for Reverb {
    fn default() -> Self {
        Self {
            engine: None,
            room: 0,
            mix: FACTORY_MIX,
            decay: 100.0,
        }
    }
}

impl Reverb {
    fn apply(&mut self, room: usize, mix: f64, decay: f64) -> bool {
        if room >= ROOMS.len() || !(0.0..=100.0).contains(&mix) || !(50.0..=180.0).contains(&decay)
        {
            return false;
        }
        if let Some(engine) = &mut self.engine {
            engine.select(room);
            if self.decay != decay {
                engine.set_decay(decay as f32 / 100.0);
            }
        }
        self.room = room;
        self.mix = mix;
        self.decay = decay;
        true
    }
}

impl Processor for Reverb {
    fn prepare(&mut self, rate: f64, _: u32, inputs: u32, outputs: u32) -> bool {
        if !(8000.0..=192000.0).contains(&rate)
            || !(1..=2).contains(&inputs)
            || !(1..=2).contains(&outputs)
        {
            return false;
        }
        self.engine = Some(Engine::new(
            rate as f32,
            self.room,
            self.mix as f32 / 100.0,
            self.decay as f32 / 100.0,
        ));
        true
    }
    fn reset(&mut self) {
        if let Some(engine) = &mut self.engine {
            engine.reset(self.room, self.mix as f32 / 100.0);
        }
    }
    fn load_preset(&mut self, id: &str) -> bool {
        ROOMS
            .iter()
            .position(|r| r.id == id)
            .is_some_and(|room| self.apply(room, FACTORY_MIX, 100.0))
    }
    fn set_parameter(&mut self, index: u32, value: f64) -> bool {
        match index {
            0 => self.apply(self.room, value, self.decay),
            1 => self.apply(self.room, self.mix, value),
            _ => false,
        }
    }
    fn get_parameter(&self, index: u32) -> Option<f64> {
        match index {
            0 => Some(self.mix),
            1 => Some(self.decay),
            _ => None,
        }
    }
    fn save_state(&self, dest: &mut [u8]) -> Option<usize> {
        let data = dest.get_mut(..18)?;
        data[0] = 1;
        data[1] = self.room as u8;
        data[2..10].copy_from_slice(&self.mix.to_le_bytes());
        data[10..18].copy_from_slice(&self.decay.to_le_bytes());
        Some(18)
    }
    fn load_state(&mut self, data: &[u8]) -> bool {
        if data.len() != 18 || data[0] != 1 {
            return false;
        }
        self.apply(
            data[1] as usize,
            f64::from_le_bytes(data[2..10].try_into().unwrap()),
            f64::from_le_bytes(data[10..18].try_into().unwrap()),
        )
    }
    fn process(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        _: &[MidiEvent],
        events: &[ParameterEvent],
        frames: u32,
        inputs: u32,
        outputs: u32,
    ) {
        let mut events = events.iter().peekable();
        for frame in 0..frames as usize {
            while let Some(event) = events.next_if(|e| e.frame == frame as u32) {
                self.set_parameter(event.index, event.value);
            }
            let source = frame * inputs as usize;
            let left = input[source];
            let right = if inputs == 2 { input[source + 1] } else { left };
            let Some(engine) = &mut self.engine else {
                output.fill(0.0);
                return;
            };
            let [l, r] = engine.tick([left, right], self.mix as f32 / 100.0);
            let out = frame * outputs as usize;
            if outputs == 1 {
                output[out] = (l + r) * 0.5;
            } else {
                output[out] = l;
                output[out + 1] = r;
            }
        }
    }
}

export_processor!(
    Reverb,
    max_frames = 4096,
    max_input_channels = 2,
    max_output_channels = 2,
    max_midi_events = 64,
    max_parameter_events = 256,
    max_transfer_bytes = 4096
);
