mod programs;
mod room;
use programs::*;
use rackforge_plugin_sdk::{MidiEvent, ParameterEvent, Processor, export_processor};
use room::Engine;

struct Reverb {
    engine: Option<Engine>,
    preset: usize,
    values: Values,
}
impl Default for Reverb {
    fn default() -> Self {
        Self {
            engine: None,
            preset: 0,
            values: DEFAULTS,
        }
    }
}
impl Reverb {
    fn apply(&mut self, preset: usize, values: Values) -> bool {
        let Some(program) = PRESETS.get(preset) else {
            return false;
        };
        if !(0..COUNT).all(|i| (MINIMUM[i]..=MAXIMUM[i]).contains(&values[i])) {
            return false;
        }
        if let Some(engine) = &mut self.engine {
            engine.configure(program.space, &self.values, &values);
        }
        self.preset = preset;
        self.values = values;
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
            PRESETS[self.preset].space,
            &self.values,
        ));
        true
    }
    fn reset(&mut self) {
        if let Some(engine) = &mut self.engine {
            engine.reset();
        }
    }
    fn load_preset(&mut self, id: &str) -> bool {
        PRESETS
            .iter()
            .position(|p| p.id == id)
            .is_some_and(|i| self.apply(i, PRESETS[i].values))
    }
    fn set_parameter(&mut self, index: u32, value: f64) -> bool {
        let mut values = self.values;
        let Some(slot) = values.get_mut(index as usize) else {
            return false;
        };
        *slot = value;
        self.apply(self.preset, values)
    }
    fn get_parameter(&self, index: u32) -> Option<f64> {
        self.values.get(index as usize).copied()
    }
    fn save_state(&self, dest: &mut [u8]) -> Option<usize> {
        let data = dest.get_mut(..2 + 8 * COUNT)?;
        data[0] = 2;
        data[1] = self.preset as u8;
        for (chunk, value) in data[2..].chunks_exact_mut(8).zip(self.values) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        Some(data.len())
    }
    fn load_state(&mut self, data: &[u8]) -> bool {
        // Keep the manifest state family compatible so the host forwards older blobs.
        match data.first() {
            Some(1) if data.len() == 18 && data[1] < 3 => (),
            Some(2) if data.len() == 2 + 8 * COUNT => (),
            _ => return false,
        }
        let mut values = DEFAULTS;
        for (chunk, value) in data[2..].chunks_exact(8).zip(&mut values) {
            *value = f64::from_le_bytes(chunk.try_into().unwrap());
        }
        self.apply(data[1] as usize, values)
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
            let [l, r] = engine.tick([left, right]);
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
