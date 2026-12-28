use std::sync::Arc;

use aidadx_core::pipeline::{
    create_tuner_ring, parse_smf_bytes, AidaEngine, AuditionQueue, BypassMode, DrumConfigSlot,
    DrumGrooveSlot, DrumPatternSlot, DrumRuntimeConfig, DrumTelemetrySnapshot, EngineOutputs,
    FileLoader, FileSource, FrequencySmoothing, GateTelemetrySnapshot, LogFn, MidiMapPreset,
    ParamSnapshot, ParameterIndex, StepPattern, TunerConsumer, TunerProcessor,
    TunerTelemetrySnapshot, DEFAULT_TUNER_RING_CAPACITY, PARAMETERS,
};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::rig::RigPreset;

const PARAM_QUEUE_CAPACITY: usize = 256;

/// Wait-free parameter command sent from the control/HMI thread to the RT audio thread.
#[derive(Debug, Clone, Copy)]
pub enum ParamCommand {
    SetCanonical { id: u32, value: f32 },
    SetSnapshot(ParamSnapshot),
}

/// Real-time audio processor owned exclusively by the JACK / dummy audio thread.
///
/// Zero heap allocations, zero blocking locks, and zero filesystem I/O inside `process_stereo`.
pub struct DwarfAudioProcessor {
    engine: AidaEngine,
    outputs: Arc<EngineOutputs>,
    cmd_rx: Consumer<ParamCommand>,
    swapped_channels: bool,
}

impl DwarfAudioProcessor {
    /// Drains any pending parameter updates and processes one stereo block in place.
    /// Real-time safe (zero allocations/frees). Batches multiple queued updates so
    /// filter/DSP coefficients are recomputed at most once per audio block.
    #[inline]
    pub fn process_stereo(&mut self, left: &mut [f32], right: &mut [f32]) {
        let mut pending_params: Option<ParamSnapshot> = None;
        while let Ok(cmd) = self.cmd_rx.pop() {
            match cmd {
                ParamCommand::SetCanonical { id, value } => {
                    let p = pending_params.get_or_insert_with(|| *self.engine.params());
                    let _ = apply_canonical_param(p, id, value);
                }
                ParamCommand::SetSnapshot(snapshot) => {
                    pending_params = Some(snapshot);
                }
            }
        }
        if let Some(next) = pending_params {
            self.engine.set_params(&next);
        }

        if self.swapped_channels {
            self.engine.process_stereo(right, left, &self.outputs);
        } else {
            self.engine.process_stereo(left, right, &self.outputs);
        }
    }
}

/// Off-RT control handle owning the background `FileLoader`, shared `EngineOutputs`,
/// and off-RT MPM `TunerProcessor`.
pub struct DwarfEngineHandle {
    sample_rate: f64,
    params: ParamSnapshot,
    outputs: Arc<EngineOutputs>,
    loader: FileLoader,
    cmd_tx: Producer<ParamCommand>,
    tuner_consumer: TunerConsumer,
    tuner_processor: TunerProcessor,
    drum_audition: Arc<AuditionQueue>,
    drum_pattern_slot: Arc<DrumPatternSlot>,
    drum_config_slot: Arc<DrumConfigSlot>,
    drum_groove_slot: Arc<DrumGrooveSlot>,
    drum_midi_map: MidiMapPreset,
}

impl DwarfEngineHandle {
    /// Creates the split `(DwarfEngineHandle, DwarfAudioProcessor)` pair and queues the
    /// bundled default model and cabinet IR on the background loader thread.
    pub fn create(
        sample_rate: f64,
        max_block_size: usize,
        swapped_channels: bool,
        logger: Option<LogFn>,
    ) -> (Self, DwarfAudioProcessor) {
        let params = ParamSnapshot::default();
        let mut engine = AidaEngine::new();
        engine.set_bypass_mode(BypassMode::Crossfade);
        engine.set_frequency_smoothing(FrequencySmoothing::Immediate);
        engine.prepare(sample_rate, max_block_size, &params);

        let (tuner_tap, tuner_consumer) = create_tuner_ring(DEFAULT_TUNER_RING_CAPACITY);
        engine.set_tuner_tap(tuner_tap);

        let outputs = Arc::new(EngineOutputs::default());
        let loader = FileLoader::spawn_with_outputs(
            engine.model_slot(),
            engine.cabinet_slot(),
            outputs.clone(),
            logger,
        );
        loader.request_model(FileSource::Default, params.param1, params.param2, true);
        loader.request_cabinet(FileSource::Default, sample_rate, true);

        let drum_audition = engine.drum_audition_queue();
        let drum_pattern_slot = engine.drum_pattern_slot();
        let drum_config_slot = engine.drum_config_slot();
        let drum_groove_slot = engine.drum_groove_slot();

        let (cmd_tx, cmd_rx) = RingBuffer::new(PARAM_QUEUE_CAPACITY);

        let handle = Self {
            sample_rate,
            params,
            outputs: outputs.clone(),
            loader,
            cmd_tx,
            tuner_consumer,
            tuner_processor: TunerProcessor::new(sample_rate),
            drum_audition,
            drum_pattern_slot,
            drum_config_slot,
            drum_groove_slot,
            drum_midi_map: MidiMapPreset::default(),
        };

        let processor = DwarfAudioProcessor {
            engine,
            outputs,
            cmd_rx,
            swapped_channels,
        };

        (handle, processor)
    }

    /// Sets any canonical AIDA-X parameter (`0..=20` legacy core or `24..=75` v1.2.0 FX)
    /// and pushes the update wait-free to the RT audio thread.
    pub fn set_parameter(&mut self, id: u32, value: f32) -> bool {
        if !apply_canonical_param(&mut self.params, id, value) {
            return false;
        }
        if !self.params.tuner.active {
            self.outputs.tuner().clear();
        }
        let _ = self.cmd_tx.push(ParamCommand::SetCanonical { id, value });
        true
    }

    /// Applies an entire `RigPreset` (model, cabinet IR, and parameter map).
    pub fn apply_rig(&mut self, rig: &RigPreset) {
        let mut next = ParamSnapshot::default();
        for (&id, &val) in &rig.params {
            let _ = apply_canonical_param(&mut next, id, val);
        }
        self.params = next;
        let _ = self.cmd_tx.push(ParamCommand::SetSnapshot(next));

        let model_src = FileSource::from_state(&rig.model);
        let cab_src = FileSource::from_state(&rig.cabinet);
        self.loader
            .request_model(model_src, next.param1, next.param2, true);
        self.loader
            .request_cabinet(cab_src, self.sample_rate, true);
    }

    /// Queues the bundled default neural model on the off-RT background loader.
    pub fn load_default_model(&self) {
        self.loader.request_model(
            FileSource::Default,
            self.params.param1,
            self.params.param2,
            true,
        );
    }

    /// Queues a neural model file from disk on the off-RT background loader.
    pub fn load_model_path(&self, path: std::path::PathBuf) {
        self.loader.request_model(
            FileSource::Path(path),
            self.params.param1,
            self.params.param2,
            true,
        );
    }

    /// Queues a cabinet IR file from disk on the off-RT background loader.
    pub fn load_cabinet_path(&self, path: std::path::PathBuf) {
        self.loader
            .request_cabinet(FileSource::Path(path), self.sample_rate, true);
    }

    /// Returns the latest `(meter_in_db, meter_out_db)` peak telemetry from the audio thread.
    pub fn take_meters(&self) -> (f32, f32) {
        self.outputs.take_meters()
    }

    /// Returns how many conditioned parameters (`0`, `1`, or `2`) the active neural model uses.
    pub fn model_input_size(&self) -> u32 {
        self.outputs.model_input_size() as u32
    }

    /// Drains the lock-free DI tap off-RT and runs pitch detection when the tuner is active.
    pub fn poll_tuner(&mut self) -> TunerTelemetrySnapshot {
        if !self.params.tuner.active {
            self.tuner_consumer.discard_all();
            return self.outputs.tuner().snapshot();
        }
        self.tuner_processor.set_ref_a4(self.params.tuner.ref_a4);
        self.tuner_processor
            .drain_ring(&mut self.tuner_consumer, self.outputs.tuner());
        self.outputs.tuner().snapshot()
    }

    pub fn params(&self) -> &ParamSnapshot {
        &self.params
    }

    /// Triggers a single lock-free drum pad audition hit (`pad: 0..12`, `velocity: 1..=127`).
    pub fn audition_drum_pad(&self, pad: usize, velocity: u8) {
        self.drum_audition.push(pad, velocity);
    }

    /// Publishes an updated step-sequencer pattern to the RT drum engine.
    pub fn set_drum_pattern(&self, pattern: StepPattern) {
        self.drum_pattern_slot.publish(pattern);
    }

    /// Publishes an updated drum runtime config (count-in, MIDI map, per-pad mixer) to the RT drum engine.
    pub fn set_drum_config(&mut self, config: DrumRuntimeConfig) {
        self.drum_midi_map = config.midi_map;
        self.drum_config_slot.publish(config);
    }

    /// Parses a Standard MIDI File (`.mid`) and publishes the compiled groove to the RT drum engine.
    pub fn load_drum_midi_bytes(&self, bytes: &[u8]) -> Result<(), String> {
        let groove = parse_smf_bytes(bytes, self.drum_midi_map).map_err(|e| format!("{e}"))?;
        self.drum_groove_slot.publish(groove);
        Ok(())
    }

    /// Reclaims retired drum handoff objects off the audio thread.
    pub fn collect_drum_garbage(&self) {
        self.drum_pattern_slot.collect_garbage();
        self.drum_config_slot.collect_garbage();
        self.drum_groove_slot.collect_garbage();
    }

    /// Returns the latest noise-gate gain reduction & detector telemetry.
    pub fn gate_telemetry(&self) -> GateTelemetrySnapshot {
        self.outputs.gate().snapshot()
    }

    /// Returns the latest drum playhead, beat-pulse & pad-hit telemetry (clearing transient hit bits).
    pub fn drum_telemetry(&self) -> DrumTelemetrySnapshot {
        self.outputs.drums().take_snapshot()
    }
}

/// Applies either a legacy DPF parameter (`0..=20`) or an extended v1.2.0 parameter (`24..=75`).
pub fn apply_canonical_param(snapshot: &mut ParamSnapshot, id: u32, value: f32) -> bool {
    if !value.is_finite() {
        return false;
    }
    if let Some(desc) = PARAMETERS.get(id as usize) {
        return snapshot.set(desc.index, value);
    }
    snapshot.set_extended_param(id, value)
}

/// Helper to look up a legacy `ParameterIndex` by numeric ID (`0..=23`).
#[allow(dead_code)]
pub fn legacy_index(id: u32) -> Option<ParameterIndex> {
    PARAMETERS.get(id as usize).map(|d| d.index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processes_stereo_blocks_and_routes_params() {
        let (mut handle, mut proc) = DwarfEngineHandle::create(48_000.0, 128, false, None);
        assert!(handle.set_parameter(6, 3.5)); // BASS +3.5 dB
        assert!(handle.set_parameter(40, 0.0)); // DELAY bypass = off (active)
        assert!(!handle.set_parameter(999, 1.0)); // invalid ID

        let mut left = [0.05_f32; 128];
        let mut right = [0.05_f32; 128];
        proc.process_stereo(&mut left, &mut right);

        assert!(left.iter().all(|s| s.is_finite()));
        assert!(right.iter().all(|s| s.is_finite()));
    }
}
