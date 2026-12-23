//! Order ordinary window scenes and separate their popup plane.

use super::*;
use smithay::desktop::{Space, Window};

pub(super) struct WindowStackPlanes {
    pub desktop: Vec<SceneElement>,
    pub popups: Vec<StackGroup>,
}

pub(super) fn arrange(
    space: &Space<Window>,
    mut stack: Vec<StackGroup>,
    live_windows: Vec<(usize, LiveWindowScene)>,
) -> WindowStackPlanes {
    let mut popups = Vec::new();
    let landmark_ceiling = live_windows
        .iter()
        .filter(|(_, scene)| scene.above_field_landmarks)
        .map(|(stack_index, _)| *stack_index)
        .min();
    for (stack_index, scene) in live_windows {
        if !scene.popup_elements.is_empty() {
            popups.push(StackGroup {
                window: Some(scene.window.clone()),
                stack_index,
                order: u64::MAX,
                elements: scene.popup_elements,
            });
        }
        stack.push(StackGroup {
            window: Some(scene.window),
            stack_index,
            order: u64::MAX,
            elements: scene.elements,
        });
    }
    if let Some(ceiling) = landmark_ceiling {
        // Collapsed nodes remember their old Space slot, which can now be
        // higher than every remaining live window. Temporarily place desktop
        // objects below presentations without changing their saved Field depth.
        for group in stack.iter_mut().filter(|group| group.window.is_none()) {
            group.stack_index = group.stack_index.min(ceiling);
        }
    }
    sort_stack_groups(&mut stack);
    crate::window::stacking::sort_above_parents(space, &mut stack, |group| group.window.as_ref());
    let desktop = stack
        .into_iter()
        .rev()
        .flat_map(|group| group.elements)
        .collect();

    WindowStackPlanes { desktop, popups }
}
