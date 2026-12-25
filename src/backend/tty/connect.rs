//! Bringing monitors up and letting them go, at startup and whenever one is
//! plugged in or pulled out.

use std::path::Path;

use super::*;

/// What is kept of a monitor between its cable being pulled and coming back.
/// The `Output` is what the rest of Halley knows it by.
pub(super) struct Remembered {
    output: Output,
    dpms_enabled: bool,
    ramp: Option<Vec<u16>>,
}

/// What `TtyBackend::rescan` found.
#[derive(Default)]
pub struct Rescan {
    /// Every monitor that came, went or changed.
    pub changes: Vec<crate::session::output::OutputChange>,
    /// The events of a GPU that got its first monitor, and which GPU it is.
    pub notifier: Option<(usize, DrmDeviceNotifier)>,
}

/// A GPU and the monitors connected to it.
pub(super) struct Opened {
    pub gpu: TtyGpu,
    pub entries: Vec<DrmOutputEntry>,
}

/// Open a GPU and light every monitor connected to it. `infos` gets what
/// `halleyctl outputs` says about each of them, also those that stay dark.
pub(super) fn open_gpu(
    session: &mut LibSeatSession,
    gpu_manager: &mut TtyGpuManager,
    path: &Path,
    gpu_index: usize,
    outputs_config: &[halley_config::OutputConfig],
    infos: &mut Vec<halley_ipc::OutputInfo>,
) -> Result<Opened, Box<dyn Error>> {
    let fd = session.open(
        path,
        OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK,
    )?;
    let session_fd = Some(fd);
    let mut added_render_node = None;
    let opened = (|| -> Result<Opened, Box<dyn Error>> {
        let node = DrmNode::from_path(path)?;
        let render_node = node
            .node_with_type(NodeType::Render)
            .and_then(Result::ok)
            .unwrap_or(node);
        let drm_fd = DrmDeviceFd::new(DeviceFd::from(
            session_fd
                .as_ref()
                .expect("session fd remains owned during GPU probe")
                .try_clone()?,
        ));
        let (drm, notifier) = DrmDevice::new(drm_fd.clone(), false)?;
        let mut scanner = DrmScanner::new();
        scanner.scan_connectors(&drm)?;
        let connected = connected(&scanner);
        if connected.is_empty() {
            return Err("no connected connector found".into());
        }

        let gbm = GbmDevice::new(drm_fd.clone())?;
        gpu_manager.as_mut().add_node(render_node, gbm.clone())?;
        added_render_node = Some(render_node);
        let renderer_formats = {
            let renderer = gpu_manager.single_renderer(&render_node)?;
            renderer
                .dmabuf_formats()
                .iter()
                .copied()
                .collect::<Vec<_>>()
        };
        let allocator = GbmAllocator::new(
            gbm.clone(),
            GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
        );
        let exporter = GbmFramebufferExporter::new(gbm.clone(), NodeFilter::All);
        let mut gpu = TtyGpu {
            render_node,
            session_fd: None,
            drm_fd,
            drm_output_manager: TtyDrmOutputManager::new(
                drm,
                allocator,
                exporter,
                Some(gbm),
                SUPPORTED_COLOR_FORMATS,
                renderer_formats,
            ),
            notifier: Some(notifier),
            scanner,
            removed: false,
        };
        let mut entries = Vec::new();
        for (connector, crtc) in connected {
            let (entry, info) = light(
                gpu_manager,
                &mut gpu,
                gpu_index,
                connector,
                crtc,
                None,
                outputs_config,
            );
            infos.push(info);
            entries.extend(entry);
        }
        if entries.is_empty() {
            return Err("no output could be initialized".into());
        }
        Ok(Opened { gpu, entries })
    })();
    match opened {
        Ok(mut opened) => {
            opened.gpu.session_fd = session_fd;
            Ok(opened)
        }
        Err(err) => {
            if let Some(render_node) = added_render_node {
                gpu_manager.as_mut().remove_node(&render_node);
            }
            if let Some(fd) = session_fd {
                let _ = session.close(fd);
            }
            Err(err)
        }
    }
}

/// Every connected connector with the CRTC that can drive it, always in the
/// same order.
fn connected(scanner: &DrmScanner) -> Vec<(connector::Info, Option<crtc::Handle>)> {
    let mut connected = scanner
        .connectors()
        .values()
        .filter(|connector| connector.state() == connector::State::Connected)
        .map(|connector| {
            (
                connector.clone(),
                scanner.crtc_for_connector(&connector.handle()),
            )
        })
        .collect::<Vec<_>>();
    connected.sort_by_key(|(connector, _)| u32::from(connector.handle()));
    connected
}

/// Start showing a picture on a connected monitor. Its position is
/// provisional: `output_layout::arrange` settles it once all are up.
fn light(
    gpu_manager: &mut TtyGpuManager,
    gpu: &mut TtyGpu,
    gpu_index: usize,
    connector: connector::Info,
    crtc: Option<crtc::Handle>,
    known: Option<&Output>,
    outputs_config: &[halley_config::OutputConfig],
) -> (Option<DrmOutputEntry>, halley_ipc::OutputInfo) {
    let name = connector_name(&connector);
    let configured = outputs_config.iter().find(|cfg| cfg.name == name);
    let dark = |connector: &connector::Info| {
        connector_output_info(
            connector_name(connector),
            connector,
            None,
            configured.and_then(|cfg| cfg.offset).unwrap_or_default(),
            VrrInfo {
                configured: configured.map(|cfg| cfg.vrr).unwrap_or_default(),
                supported: false,
                active: false,
            },
            configured.map_or(1.0, |cfg| cfg.scale),
        )
    };
    if connector.modes().is_empty() {
        tracing::warn!("output {name:?}: connected connector advertises no modes");
        let info = dark(&connector);
        return (None, info);
    }
    let Some(crtc) = crtc else {
        tracing::warn!("output {name:?}: connected connector has no available CRTC");
        let info = dark(&connector);
        return (None, info);
    };
    let target = output_target(&connector, configured);
    let offset = target.offset.unwrap_or_default();
    let vrr = target.vrr;
    let mode = target.mode;
    let output = known.cloned().unwrap_or_else(|| {
        Output::new(
            name.clone(),
            PhysicalProperties {
                size: (0, 0).into(),
                subpixel: Subpixel::Unknown,
                make: "halley-next".into(),
                model: "tty".into(),
                serial_number: "unknown".into(),
            },
        )
    });
    // Another monitor may be on the same connector now.
    for old in output.modes() {
        output.delete_mode(old);
    }
    output.change_current_state(
        Some(drm_output_mode(&mode)),
        Some(target.transform),
        Some(smithay::output::Scale::Fractional(target.scale)),
        Some(offset.into()),
    );
    output.set_preferred(drm_output_mode(&default_mode(&connector)));
    let result = (|| -> Result<TtyDrmOutput, Box<dyn Error>> {
        let mut renderer = gpu_manager.single_renderer(&gpu.render_node)?;
        Ok(gpu
            .drm_output_manager
            .lock()
            .initialize_output::<GlesRenderer, SolidColorRenderElement>(
                crtc,
                mode,
                &[connector.handle()],
                &output,
                None,
                renderer.as_mut(),
                &DrmOutputRenderElements::default(),
            )?)
    })();
    let drm_output = match result {
        Ok(drm_output) => drm_output,
        Err(err) => {
            tracing::error!("failed to initialize output {name:?}: {err}");
            let info = dark(&connector);
            return (None, info);
        }
    };
    let vrr_support = query_vrr_support(&drm_output, connector.handle(), &name);
    let requested_vrr = configured_vrr_target(vrr, false, vrr_support);
    if let Err(err) = drm_output.with_compositor(|compositor| compositor.use_vrr(requested_vrr)) {
        tracing::warn!(
            "output {name:?}: failed to set initial VRR state to {requested_vrr}: {err}"
        );
    }
    let vrr_active = drm_output.with_compositor(|compositor| compositor.vrr_enabled());
    warn_vrr_configuration(&name, vrr, vrr_support);
    let info = connector_output_info(
        name,
        &connector,
        Some(mode),
        offset,
        VrrInfo {
            configured: vrr,
            supported: vrr_is_supported(vrr_support),
            active: vrr_active,
        },
        target.scale,
    );
    let gamma = gamma::GammaState::new(gpu.drm_output_manager.device(), crtc);
    let entry = DrmOutputEntry {
        gpu_index,
        render_node: gpu.render_node,
        crtc,
        connector,
        current_mode: mode,
        configured_vrr: vrr,
        vrr_support,
        vrr_active,
        vrr_failure_warned_for: None,
        direct_scanout_active: None,
        wake: wake::WakeProgress::default(),
        output,
        drm_output,
        dmabuf_feedback: None,
        pending: false,
        deferred_frame: None,
        dpms_enabled: true,
        enabled: true,
        gamma,
        composed_frame: None,
    };
    (Some(entry), info)
}

/// Whether a connector still has what its monitor was set up with. Its list of
/// modes can fill in late, and a different monitor can take its place while
/// nobody was looking.
fn still_fits(
    entry: &DrmOutputEntry,
    now: &connector::Info,
    outputs_config: &[halley_config::OutputConfig],
) -> bool {
    if entry.connector.modes() == now.modes() {
        return true;
    }
    let configured = outputs_config
        .iter()
        .find(|cfg| cfg.name == entry.output.name());
    now.modes().contains(&entry.current_mode)
        && output_target(&entry.connector, configured).mode == output_target(now, configured).mode
}

impl TtyBackend {
    /// Compare the monitors that are connected now with those that are in use,
    /// let go of the ones that went and light the ones that came.
    ///
    /// `device` is the GPU the kernel reported a change for. One without any
    /// monitors is left alone until then, and is opened here.
    ///
    /// When the last monitor goes, it is still reported as it was, so that its
    /// windows stay where they are until there is a monitor again.
    pub fn rescan(
        &mut self,
        outputs_config: &[halley_config::OutputConfig],
        device: Option<libc::dev_t>,
    ) -> Rescan {
        let mut before = self.output_states();
        before.extend(self.stranded.clone());
        let mut scanned = Vec::new();
        for gpu in &mut self.gpus {
            if gpu.removed {
                scanned.push(Some(Vec::new()));
                continue;
            }
            let scan = gpu.scanner.scan_connectors(gpu.drm_output_manager.device());
            scanned.push(match scan {
                Ok(_) => Some(connected(&gpu.scanner)),
                Err(err) => {
                    tracing::warn!("tty: failed to look for monitors: {err}");
                    None
                }
            });
        }

        // First let go of everything that went: a new monitor can need the
        // CRTC of an old one.
        let all_dark = !self.drm_outputs.is_empty()
            && self.drm_outputs.iter().all(|entry| !entry.dpms_enabled);
        let entries = std::mem::take(&mut self.drm_outputs);
        for mut entry in entries {
            let kept = match &scanned[entry.gpu_index] {
                None => true,
                Some(connected) => connected
                    .iter()
                    .find(|(connector, _)| connector.handle() == entry.connector.handle())
                    .filter(|(connector, _)| still_fits(&entry, connector, outputs_config))
                    .map(|(connector, _)| entry.connector = connector.clone())
                    .is_some(),
            };
            if kept {
                self.drm_outputs.push(entry);
                continue;
            }
            let name = entry.output.name();
            tracing::info!("output {name:?}: disconnected");
            entry.discard_deferred_frame();
            self.remembered.insert(
                name,
                Remembered {
                    output: entry.output.clone(),
                    dpms_enabled: entry.dpms_enabled,
                    ramp: entry.gamma.ramp(),
                },
            );
        }

        let mut infos = Vec::new();
        let mut lit = Vec::new();
        for (gpu_index, connected) in scanned.into_iter().enumerate() {
            for (connector, crtc) in connected.unwrap_or_default() {
                let name = connector_name(&connector);
                if self
                    .drm_outputs
                    .iter()
                    .any(|entry| entry.output.name() == name)
                {
                    continue;
                }
                let known = self.remembered.get(&name);
                let (entry, info) = light(
                    &mut self.gpu_manager,
                    &mut self.gpus[gpu_index],
                    gpu_index,
                    connector,
                    crtc,
                    known.map(|known| &known.output),
                    outputs_config,
                );
                infos.push(info);
                lit.extend(entry);
            }
        }
        let mut notifier = None;
        if let Some(path) = device.and_then(|device| self.unused_gpu(device)) {
            let gpu_index = self.gpus.len();
            match open_gpu(
                &mut self.session,
                &mut self.gpu_manager,
                &path,
                gpu_index,
                outputs_config,
                &mut infos,
            ) {
                Ok(mut opened) => {
                    notifier = opened
                        .gpu
                        .notifier
                        .take()
                        .map(|notifier| (gpu_index, notifier));
                    self.gpus.push(opened.gpu);
                    lit.extend(opened.entries);
                }
                Err(err) => tracing::debug!("tty: GPU {}: {err}", path.display()),
            }
        }

        let now = std::time::Instant::now();
        for mut entry in lit {
            let name = entry.output.name();
            tracing::info!("output {name:?}: connected");
            entry.dmabuf_feedback = dmabuf::surface_feedback(
                &entry.drm_output,
                self.primary_formats.clone(),
                self.primary_render_node,
                entry.render_node,
            )
            .ok();
            let known = self.remembered.remove(&name);
            // Some monitors drop off the bus when they are powered off and
            // come back by themselves. That is not the user asking for light.
            let powered = known.as_ref().map_or(!all_dark, |known| known.dpms_enabled);
            if let Some(ramp) = known.and_then(|known| known.ramp)
                && let Err(err) = entry.gamma.set(
                    self.gpus[entry.gpu_index].drm_output_manager.device(),
                    Some(ramp),
                    true,
                )
            {
                tracing::warn!("output {name:?}: failed to restore gamma: {err}");
            }
            if powered {
                entry.wake.woken(now);
            } else if let Err(err) = entry
                .drm_output
                .with_compositor(|compositor| compositor.clear())
            {
                tracing::warn!("output {name:?}: failed to stay powered off: {err}");
            } else {
                entry.dpms_enabled = false;
            }
            self.drm_outputs.push(entry);
        }
        // As at startup, whatever came and went since.
        self.drm_outputs
            .sort_by_key(|entry| (entry.gpu_index, u32::from(entry.connector.handle())));
        // With only monitors left that a display tool turned off, one has to come
        // back on, or there would be no way to see anything.
        if self.drm_outputs.iter().all(|entry| !entry.enabled)
            && let Some(entry) = self.drm_outputs.first_mut()
        {
            entry.enabled = true;
            if entry.dpms_enabled {
                entry.wake.woken(now);
            }
        }
        self.refresh_output_power_support();

        let names = self
            .gpus
            .iter()
            .filter(|gpu| !gpu.removed)
            .flat_map(|gpu| connected(&gpu.scanner))
            .map(|(connector, _)| connector_name(&connector))
            .collect::<Vec<_>>();
        self.ipc_output_info.retain(|known| {
            names.contains(&known.name) && !infos.iter().any(|info| info.name == known.name)
        });
        self.ipc_output_info.extend(infos);

        let came = self.drm_outputs.iter().any(|entry| {
            !before
                .iter()
                .any(|state| state.output == entry.output && state.enabled)
        });
        if came {
            self.arrange(outputs_config);
        }
        self.sync_output_info();
        let after = self.output_states();
        let Some(first) = self.drm_outputs.first() else {
            // Nothing left to move to.
            self.stranded = before
                .iter()
                .find(|state| state.output == self.primary_output)
                .or(before.first())
                .cloned();
            let Some(stranded) = &self.stranded else {
                return Rescan::default();
            };
            self.primary_output = stranded.output.clone();
            let changes = before
                .iter()
                .filter(|state| state.output != stranded.output)
                .map(|state| crate::session::output::OutputChange {
                    before: state.clone(),
                    after: gone(state),
                })
                .collect();
            return Rescan { changes, notifier };
        };
        self.primary_output = first.output.clone();
        self.stranded = None;
        Rescan {
            changes: changes(&before, &after),
            notifier,
        }
    }

    /// The path of a GPU that is not in use yet.
    fn unused_gpu(&self, device: libc::dev_t) -> Option<std::path::PathBuf> {
        let in_use = self
            .gpus
            .iter()
            .any(|gpu| !gpu.removed && gpu.drm_output_manager.device().device_id() == device);
        if in_use {
            return None;
        }
        udev::all_gpus(self.session.seat())
            .ok()?
            .into_iter()
            .find(|path| {
                smithay::reexports::rustix::fs::stat(path)
                    .is_ok_and(|stat| stat.st_rdev as libc::dev_t == device)
            })
    }

    /// Put every monitor that is on where it would be had Halley started with
    /// exactly these.
    fn arrange(&mut self, outputs_config: &[halley_config::OutputConfig]) {
        let on = self
            .drm_outputs
            .iter()
            .filter(|entry| entry.enabled)
            .collect::<Vec<_>>();
        let monitors = on
            .iter()
            .map(|entry| {
                let offset = outputs_config
                    .iter()
                    .find(|cfg| cfg.name == entry.output.name())
                    .and_then(|cfg| cfg.offset);
                crate::backend::output_layout::Monitor::new(
                    offset,
                    drm_output_mode(&entry.current_mode).size,
                    entry.output.current_transform(),
                    entry.output.current_scale().fractional_scale(),
                )
            })
            .collect::<Vec<_>>();
        match crate::backend::output_layout::arrange(&monitors) {
            Ok(locations) => {
                for (entry, location) in on.iter().zip(locations) {
                    entry
                        .output
                        .change_current_state(None, None, None, Some(location));
                }
            }
            Err(err) => tracing::error!("output layout unchanged: {err}"),
        }
    }
}

fn gone(state: &crate::session::output::OutputState) -> crate::session::output::OutputState {
    crate::session::output::OutputState {
        enabled: false,
        ..state.clone()
    }
}

/// What is different about each monitor. One that is not in a list is off.
fn changes(
    before: &[crate::session::output::OutputState],
    after: &[crate::session::output::OutputState],
) -> Vec<crate::session::output::OutputChange> {
    let find = |states: &[crate::session::output::OutputState], output: &Output| {
        states.iter().find(|state| state.output == *output).cloned()
    };
    let went = before
        .iter()
        .filter(|state| find(after, &state.output).is_none())
        .map(|state| (state.clone(), gone(state)));
    let came_or_stayed = after.iter().map(|state| {
        let before = find(before, &state.output).unwrap_or_else(|| gone(state));
        (before, state.clone())
    });
    went.chain(came_or_stayed)
        .filter(|(before, after)| before.differs(after))
        .map(|(before, after)| crate::session::output::OutputChange { before, after })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::changes;
    use crate::session::output::OutputState;
    use smithay::output::{Mode, Output, PhysicalProperties, Subpixel};

    fn state(name: &str, x: i32) -> OutputState {
        let properties = PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: String::new(),
            model: String::new(),
            serial_number: String::new(),
        };
        OutputState {
            output: Output::new(name.into(), properties),
            enabled: true,
            mode: Mode {
                size: (1920, 1080).into(),
                refresh: 60_000,
            },
            location: (x, 0).into(),
            transform: smithay::utils::Transform::Normal,
            scale: 1.0,
            adaptive_sync: false,
            adaptive_sync_supported: false,
        }
    }

    #[test]
    fn a_pulled_monitor_is_off_and_the_others_are_not_mentioned() {
        let (one, two) = (state("DP-1", 0), state("DP-2", 1920));
        let changes = changes(&[one.clone(), two.clone()], &[two]);
        let [change] = &changes[..] else {
            panic!("{changes:?}")
        };
        assert_eq!(change.after.output, one.output);
        assert!(change.before.enabled && !change.after.enabled);
        assert_eq!(change.after.location, one.location);
    }

    #[test]
    fn a_new_monitor_was_off_and_one_that_makes_way_moved() {
        let old = state("DP-2", 0);
        let moved = OutputState {
            location: (1920, 0).into(),
            ..old.clone()
        };
        let new = state("DP-1", 0);
        let changes = changes(&[old], &[new.clone(), moved.clone()]);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].after.output, new.output);
        assert!(!changes[0].before.enabled && changes[0].after.enabled);
        assert_eq!(changes[1].after.output, moved.output);
        assert!(changes[1].before.enabled);
        assert_eq!(changes[1].after.location, (1920, 0).into());
    }

    #[test]
    fn swapping_the_only_monitor_turns_one_off_and_the_other_on() {
        let (old, new) = (state("DP-1", 0), state("HDMI-A-1", 0));
        let changes = changes(&[old], &[new]);
        let on = changes
            .iter()
            .map(|change| (change.before.enabled, change.after.enabled));
        assert_eq!(on.collect::<Vec<_>>(), [(true, false), (false, true)]);
    }
}
