//! Creating a VST3 instance and the object both halves share.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use studio_host_common::{PluginDescriptor, param_queue};
use studio_plugin::{
    ParamDescriptor, PluginError, ProcessSetup, ProcessorInfo, ProcessorInstance, ProcessorState,
};
use vst3::Steinberg::Vst::{
    BusInfo, IAudioProcessor, IAudioProcessorTrait, IComponent, IComponentHandler, IComponentTrait,
    IConnectionPoint, IConnectionPointTrait, IEditController, IEditControllerTrait,
    IHostApplication, IMidiMapping, IMidiMappingTrait, ParameterInfo, SpeakerArrangement,
    String128,
};
use vst3::Steinberg::{FUnknown, IBStream, IPluginBaseTrait, kResultOk, kResultTrue};
use vst3::{ComPtr, ComWrapper};

use super::controller::Vst3Controller;
use super::host::{ComponentHandler, HandlerState, HostApplication, MemoryStream, PlugFrame, raw};
use super::module::Module;
use super::processor::{Buses, Vst3Processor};
use super::strings::{from_utf16, parse_cid};
use crate::config::{
    BLOB_MAGIC, DIR_INPUT, DIR_OUTPUT, EDIT_QUEUE, MAPPING_BUS, MEDIA_AUDIO, MEDIA_EVENT,
    PITCH_BEND_CONTROLLER, PROCESS_REALTIME, SAMPLE_32, STEREO,
};
use crate::params::{self, BendParams, Vst3Param};

/// The plugin objects. Shared by the processor and the controller; the last
/// one dropped shuts the plugin down.
pub(crate) struct Plugin {
    pub(crate) component: ComPtr<IComponent>,
    pub(crate) processor: ComPtr<IAudioProcessor>,
    pub(crate) controller: ComPtr<IEditController>,
    /// Set when the controller is a separate object.
    connection: Option<(ComPtr<IConnectionPoint>, ComPtr<IConnectionPoint>)>,
    separate_controller: bool,
    pub(crate) handler: ComWrapper<ComponentHandler>,
    /// Resize requests from an editor view; editors open on macOS only.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(crate) frame: ComWrapper<PlugFrame>,
    _host: ComWrapper<HostApplication>,
    /// Released last, after every object from the module.
    _module: Arc<Module>,
}

// SAFETY: VST3 splits threads by interface: the audio thread only calls
// `IAudioProcessor::process` and `setProcessing` through `Vst3Processor`,
// the UI thread everything else through `Vst3Controller`. Neither half is
// shared between threads, and the plugin is dropped from one of them.
unsafe impl Send for Plugin {}
// SAFETY: see `Send`.
unsafe impl Sync for Plugin {}

impl Drop for Plugin {
    fn drop(&mut self) {
        // SAFETY: the reverse of `instantiate`, on live objects.
        unsafe {
            self.processor.setProcessing(0);
            self.component.setActive(0);
            if let Some((component, controller)) = &self.connection {
                component.disconnect(controller.as_ptr());
                controller.disconnect(component.as_ptr());
            }
            self.controller.setComponentHandler(std::ptr::null_mut());
            if self.separate_controller {
                self.controller.terminate();
            }
            self.component.terminate();
        }
    }
}

fn create_error(info: &ProcessorInfo, reason: impl ToString) -> PluginError {
    PluginError::CreateFailed {
        id: info.id.clone(),
        reason: reason.to_string(),
    }
}

fn state_error(info: &ProcessorInfo, reason: impl ToString) -> PluginError {
    PluginError::InvalidState {
        id: info.id.clone(),
        reason: reason.to_string(),
    }
}

/// Splits a saved blob into component and controller state.
fn split_blob(blob: &[u8]) -> Option<(&[u8], &[u8])> {
    let rest = blob.strip_prefix(BLOB_MAGIC.as_slice())?;
    let (length, rest) = rest.split_first_chunk::<4>()?;
    let length = usize::try_from(u32::from_le_bytes(*length)).ok()?;
    (length <= rest.len()).then(|| rest.split_at(length))
}

/// Joins component and controller state into a blob.
pub(crate) fn join_blob(component: &[u8], controller: &[u8]) -> Vec<u8> {
    let length = u32::try_from(component.len()).unwrap_or(u32::MAX);
    let mut blob = Vec::with_capacity(BLOB_MAGIC.len() + 4 + component.len() + controller.len());
    blob.extend_from_slice(BLOB_MAGIC);
    blob.extend_from_slice(&length.to_le_bytes());
    blob.extend_from_slice(component);
    blob.extend_from_slice(controller);
    blob
}

impl Plugin {
    /// Saves component and controller state. `None` when the component
    /// fails to write its state. A controller without state of its own
    /// (`getState` not implemented) adds an empty chunk.
    pub(crate) fn save(&self) -> Option<Vec<u8>> {
        let component = ComWrapper::new(MemoryStream::default());
        let controller = ComWrapper::new(MemoryStream::default());
        // SAFETY: the streams live through the calls.
        unsafe {
            if self.component.getState(raw::<_, IBStream>(&component)) != kResultOk {
                return None;
            }
            if self.controller.getState(raw::<_, IBStream>(&controller)) != kResultOk {
                return Some(join_blob(&component.bytes(), &[]));
            }
        }
        Some(join_blob(&component.bytes(), &controller.bytes()))
    }

    /// Restores a blob from `save`, or syncs the controller with the
    /// component's defaults when `blob` is empty.
    fn restore(&self, blob: &[u8]) -> Result<(), String> {
        // SAFETY: the streams live through the calls.
        unsafe {
            if blob.is_empty() {
                let stream = ComWrapper::new(MemoryStream::default());
                if self.component.getState(raw::<_, IBStream>(&stream)) == kResultOk {
                    stream.rewind();
                    self.controller
                        .setComponentState(raw::<_, IBStream>(&stream));
                }
                return Ok(());
            }
            let (component, controller) =
                split_blob(blob).ok_or_else(|| "the saved state is not VST3 state".to_string())?;
            let stream = MemoryStream::reading(component);
            if self.component.setState(raw::<_, IBStream>(&stream)) != kResultOk {
                return Err("the plugin rejected its saved state".into());
            }
            stream.rewind();
            self.controller
                .setComponentState(raw::<_, IBStream>(&stream));
            if !controller.is_empty() {
                let stream = MemoryStream::reading(controller);
                self.controller.setState(raw::<_, IBStream>(&stream));
            }
        }
        Ok(())
    }

    /// Every parameter the controller reports.
    fn parameters(&self) -> Vec<Vst3Param> {
        // SAFETY: plain controller queries with writable structs.
        unsafe {
            (0..self.controller.getParameterCount())
                .filter_map(|index| {
                    let mut info: ParameterInfo = std::mem::zeroed();
                    (self.controller.getParameterInfo(index, &mut info) == kResultOk).then(|| {
                        Vst3Param {
                            id: info.id,
                            title: from_utf16(&info.title),
                            step_count: info.stepCount,
                            default_normalized: info.defaultNormalizedValue,
                            flags: info.flags,
                        }
                    })
                })
                .collect()
        }
    }

    /// The parameters pitch bend drives, from the controller's
    /// `IMidiMapping`. VST3 has no pitch bend event, so this is how bend
    /// reaches the processor.
    fn bend_params(&self) -> BendParams {
        let mapping = self.controller.cast::<IMidiMapping>();
        params::bend_params(|channel| {
            let mapping = mapping.as_ref()?;
            let mut id = 0;
            // SAFETY: a plain query on a live controller with a writable id.
            let found = unsafe {
                mapping.getMidiControllerAssignment(
                    MAPPING_BUS,
                    channel,
                    PITCH_BEND_CONTROLLER,
                    &mut id,
                )
            } == kResultOk;
            found.then_some(id)
        })
    }

    /// The plugin's text for a normalized value.
    pub(crate) fn value_text(&self, id: u32, normalized: f64) -> Option<String> {
        // SAFETY: `text` is a writable String128.
        unsafe {
            let mut text: String128 = std::mem::zeroed();
            (self
                .controller
                .getParamStringByValue(id, normalized, &mut text)
                == kResultOk)
                .then(|| from_utf16(&text))
        }
    }

    /// Asks for stereo on every audio bus. A plugin may refuse and keep its
    /// own arrangement; `activate_buses` reads the channel counts it ended up
    /// with. Called before `setupProcessing`, while inactive.
    fn set_bus_arrangements(&self) {
        // SAFETY: the arrays live through the call and hold `count` entries.
        unsafe {
            let ins = self.bus_count(MEDIA_AUDIO, DIR_INPUT);
            let outs = self.bus_count(MEDIA_AUDIO, DIR_OUTPUT);
            let mut in_arr: Vec<SpeakerArrangement> = (0..ins).map(|_| STEREO).collect();
            let mut out_arr: Vec<SpeakerArrangement> = (0..outs).map(|_| STEREO).collect();
            self.processor
                .setBusArrangements(in_arr.as_mut_ptr(), ins, out_arr.as_mut_ptr(), outs);
        }
    }

    fn bus_count(&self, media: i32, dir: i32) -> i32 {
        // SAFETY: a plain query on a live component.
        unsafe { self.component.getBusCount(media, dir).max(0) }
    }

    /// Activates every audio bus and the first event input. Called after
    /// `setupProcessing` and before `setActive`, as the VST3 workflow asks.
    /// The main output must activate; another bus that fails is left
    /// inactive and gets no channels.
    fn activate_buses(&self) -> Result<ActiveBuses, String> {
        let channels = |dir: i32| -> Result<Vec<usize>, String> {
            (0..self.bus_count(MEDIA_AUDIO, dir))
                .map(|index| {
                    // SAFETY: bus calls with a writable struct on a live,
                    // inactive component.
                    unsafe {
                        if self.component.activateBus(MEDIA_AUDIO, dir, index, 1) != kResultOk {
                            if dir == DIR_OUTPUT && index == 0 {
                                return Err("the plugin failed to activate its main output".into());
                            }
                            return Ok(0);
                        }
                        let mut info: BusInfo = std::mem::zeroed();
                        let found = self
                            .component
                            .getBusInfo(MEDIA_AUDIO, dir, index, &mut info)
                            == kResultOk;
                        Ok(if found {
                            usize::try_from(info.channelCount).unwrap_or(0)
                        } else {
                            0
                        })
                    }
                })
                .collect()
        };
        let inputs = channels(DIR_INPUT)?;
        let outputs = channels(DIR_OUTPUT)?;
        let events = self.bus_count(MEDIA_EVENT, DIR_INPUT) > 0
            // SAFETY: as above.
            && unsafe { self.component.activateBus(MEDIA_EVENT, DIR_INPUT, 0, 1) } == kResultOk;
        Ok(ActiveBuses {
            inputs,
            outputs,
            events,
        })
    }
}

/// Channel counts of the audio buses, in bus order, and whether notes can
/// be sent.
struct ActiveBuses {
    inputs: Vec<usize>,
    outputs: Vec<usize>,
    events: bool,
}

/// Loads the module, creates and restores the plugin, activates it for
/// `setup` and splits it into a processor and a controller.
pub(crate) fn instantiate(
    descriptor: &PluginDescriptor,
    info: &ProcessorInfo,
    state: &ProcessorState,
    setup: &ProcessSetup,
) -> Result<ProcessorInstance, PluginError> {
    let module = Module::load(&descriptor.path).map_err(|e| create_error(info, e))?;
    let cid = parse_cid(&descriptor.format_id).ok_or_else(|| create_error(info, "bad class id"))?;
    let host = ComWrapper::new(HostApplication);
    let host_unknown = raw::<_, IHostApplication>(&host).cast::<FUnknown>();

    let component = module
        .create::<IComponent>(&cid)
        .ok_or_else(|| create_error(info, "the factory did not create the component"))?;
    // SAFETY: COM calls on live objects; every pointer passed lives through
    // the call.
    let (processor, controller, separate, connection) = unsafe {
        if component.initialize(host_unknown) != kResultOk {
            return Err(create_error(info, "the component failed to initialize"));
        }
        let processor = component
            .cast::<IAudioProcessor>()
            .ok_or_else(|| create_error(info, "the component is not an audio processor"))?;
        let (controller, separate) = match component.cast::<IEditController>() {
            Some(controller) => (controller, false),
            None => {
                let mut controller_cid = [0; 16];
                if component.getControllerClassId(&mut controller_cid) != kResultTrue
                    && component.getControllerClassId(&mut controller_cid) != kResultOk
                {
                    component.terminate();
                    return Err(create_error(info, "the plugin has no edit controller"));
                }
                let Some(controller) = module.create::<IEditController>(&controller_cid) else {
                    component.terminate();
                    return Err(create_error(info, "the edit controller was not created"));
                };
                if controller.initialize(host_unknown) != kResultOk {
                    component.terminate();
                    return Err(create_error(
                        info,
                        "the edit controller failed to initialize",
                    ));
                }
                (controller, true)
            }
        };
        let connection = match (
            component.cast::<IConnectionPoint>(),
            controller.cast::<IConnectionPoint>(),
        ) {
            (Some(a), Some(b)) if separate => {
                a.connect(b.as_ptr());
                b.connect(a.as_ptr());
                Some((a, b))
            }
            _ => None,
        };
        (processor, controller, separate, connection)
    };

    let (sender, receiver) = param_queue();
    let (edits_in, edits_out) = rtrb::RingBuffer::new(EDIT_QUEUE);
    let handler = ComWrapper::new(ComponentHandler {
        state: Mutex::new(None),
    });
    let plugin = Arc::new(Plugin {
        component,
        processor,
        controller,
        connection,
        separate_controller: separate,
        handler,
        frame: ComWrapper::new(PlugFrame::default()),
        _host: host,
        _module: module,
    });
    // SAFETY: the handler outlives the controller's use of it; `Drop`
    // clears it.
    unsafe {
        plugin
            .controller
            .setComponentHandler(raw::<_, IComponentHandler>(&plugin.handler));
    }
    plugin.set_bus_arrangements();
    plugin
        .restore(&state.blob.0)
        .map_err(|e| state_error(info, e))?;

    let all = plugin.parameters();
    let steps: HashMap<u32, i32> = all.iter().map(|p| (p.id, p.step_count)).collect();
    let mut step_table: Vec<(u32, i32)> = steps.iter().map(|(&id, &s)| (id, s)).collect();
    step_table.sort_unstable();
    let descriptors: Vec<ParamDescriptor> = all
        .iter()
        .filter(|param| params::visible(param))
        .map(|param| {
            params::descriptor(param, |normalized| {
                plugin
                    .value_text(param.id, normalized)
                    .unwrap_or_else(|| format!("{normalized:.2}"))
            })
        })
        .collect();
    *plugin
        .handler
        .state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(HandlerState {
        steps,
        ui: sender,
        processor: edits_in,
    });

    // Saved values: the controller now, the processor with the first block.
    let initial: Vec<(u32, f64)> = state
        .params
        .iter()
        .filter_map(|value| {
            let steps = step_table
                .binary_search_by_key(&value.id.0, |&(id, _)| id)
                .ok()
                .map(|at| step_table[at].1)?;
            descriptors
                .iter()
                .any(|d| d.id == value.id)
                .then(|| (value.id.0, params::to_normalized(steps, value.value)))
        })
        .collect();
    // SAFETY: COM calls on live objects with a filled-in setup.
    unsafe {
        for &(id, normalized) in &initial {
            plugin.controller.setParamNormalized(id, normalized);
        }
        let mut process_setup = vst3::Steinberg::Vst::ProcessSetup {
            processMode: PROCESS_REALTIME,
            symbolicSampleSize: SAMPLE_32,
            maxSamplesPerBlock: i32::try_from(setup.max_block_frames).unwrap_or(i32::MAX),
            sampleRate: f64::from(setup.sample_rate),
        };
        if plugin.processor.setupProcessing(&mut process_setup) != kResultOk {
            return Err(create_error(
                info,
                "the plugin rejected the sample rate or block size",
            ));
        }
    }
    let active = plugin.activate_buses().map_err(|e| create_error(info, e))?;
    // SAFETY: COM calls on live objects, after the buses are set up.
    let latency = unsafe {
        if plugin.component.setActive(1) != kResultOk {
            return Err(create_error(info, "the plugin failed to activate"));
        }
        plugin.processor.getLatencySamples()
    };

    let bends = plugin.bend_params();
    let buses = Buses::new(&active.inputs, &active.outputs, setup.max_block_frames);
    let processor = Vst3Processor::new(
        Arc::clone(&plugin),
        buses,
        active.events,
        step_table,
        edits_out,
        initial,
        bends,
        latency,
        *setup,
    );
    let controller = Vst3Controller::new(plugin, descriptors, receiver);
    Ok(ProcessorInstance {
        processor: Box::new(processor),
        controller: Box::new(controller),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blob_round_trips() {
        let blob = join_blob(b"abc", b"de");
        assert_eq!(split_blob(&blob), Some((&b"abc"[..], &b"de"[..])));
        assert_eq!(split_blob(b"nope"), None);
    }
}
