use std::time::Duration;

use native_gui_core::image_resource::{
    AnimationData, AnimationFrame, AnimationResourceId, ImageData, ImageResourceCapabilities,
    ImageResourceId, LoopCount,
};
use native_gui_core::{Backend, GuiError, WidgetId, WidgetKind, WidgetSpec};
use native_gui_mock::MockBackend;

fn create_rgba_resource(backend: &mut MockBackend, id: u64, r: u8) -> ImageResourceId {
    let res_id = ImageResourceId(id);
    let data = ImageData::from_rgba(2, 2, vec![r; 16]).unwrap();
    backend.load_image_resource(res_id, &data).unwrap();
    res_id
}

fn create_test_widget(backend: &mut MockBackend, id: u64, kind: WidgetKind) -> WidgetId {
    let widget_id = WidgetId(id);
    let spec = WidgetSpec::new(widget_id, kind);
    backend.create_widget(&spec).unwrap();
    widget_id
}

#[test]
fn animated_image_frame_ordering_and_virtual_clock_timing() {
    let mut backend = MockBackend::default();

    let img1 = create_rgba_resource(&mut backend, 1, 10);
    let img2 = create_rgba_resource(&mut backend, 2, 20);
    let img3 = create_rgba_resource(&mut backend, 3, 30);

    let anim_data = AnimationData::new(
        vec![
            AnimationFrame::new(img1, Duration::from_millis(50)).unwrap(),
            AnimationFrame::new(img2, Duration::from_millis(100)).unwrap(),
            AnimationFrame::new(img3, Duration::from_millis(50)).unwrap(),
        ],
        LoopCount::Count(1),
    )
    .unwrap();

    let anim_id = backend.load_animation_resource(&anim_data).unwrap();
    assert_eq!(backend.animation_resource(anim_id), Some(&anim_data));

    let widget = create_test_widget(&mut backend, 100, WidgetKind::Image);
    backend.show(widget).unwrap();

    // Set animation: autoplays from frame 0
    backend.set_image_animation(widget, Some(anim_id)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img1));

    let state = backend.widget_animation_state(widget).unwrap();
    assert_eq!(state.current_frame, 0);
    assert_eq!(state.completed_loops, 0);
    assert!(state.playing);
    assert!(!state.paused);
    assert!(!state.finished);

    // Advance 49 ms: frame 0 still active
    backend.advance_time(Duration::from_millis(49)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img1));
    assert_eq!(
        backend
            .widget_animation_state(widget)
            .unwrap()
            .current_frame,
        0
    );

    // Advance 1 ms (total 50 ms): deadline for frame 0 reached, advances to frame 1
    backend.advance_time(Duration::from_millis(1)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img2));
    assert_eq!(
        backend
            .widget_animation_state(widget)
            .unwrap()
            .current_frame,
        1
    );

    // Advance 99 ms: frame 1 still active
    backend.advance_time(Duration::from_millis(99)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img2));

    // Advance 1 ms (total 150 ms): advances to frame 2
    backend.advance_time(Duration::from_millis(1)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img3));
    assert_eq!(
        backend
            .widget_animation_state(widget)
            .unwrap()
            .current_frame,
        2
    );

    // Advance 50 ms (total 200 ms): frame 2 ends, loop 1 finishes
    backend.advance_time(Duration::from_millis(50)).unwrap();
    let final_state = backend.widget_animation_state(widget).unwrap();
    assert_eq!(final_state.completed_loops, 1);
    assert!(final_state.finished);
    assert!(!final_state.playing);

    // One finish event recorded
    assert_eq!(backend.animation_finished_events(), &[widget]);

    // Further time advance does not change frame
    backend.advance_time(Duration::from_secs(1)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img3));
}

#[test]
fn animated_image_multi_loop_and_finite_completion() {
    let mut backend = MockBackend::default();

    let img1 = create_rgba_resource(&mut backend, 1, 1);
    let img2 = create_rgba_resource(&mut backend, 2, 2);

    let anim_data = AnimationData::new(
        vec![
            AnimationFrame::new(img1, Duration::from_millis(20)).unwrap(),
            AnimationFrame::new(img2, Duration::from_millis(30)).unwrap(),
        ],
        LoopCount::Count(2),
    )
    .unwrap();

    let anim_id = backend.load_animation_resource(&anim_data).unwrap();

    let widget = create_test_widget(&mut backend, 101, WidgetKind::Image);
    backend.show(widget).unwrap();
    backend.set_image_animation(widget, Some(anim_id)).unwrap();

    // Cycle 1: 50 ms total
    backend.advance_time(Duration::from_millis(20)).unwrap(); // frame 1
    assert_eq!(backend.widget_current_image_resource(widget), Some(img2));
    assert_eq!(
        backend
            .widget_animation_state(widget)
            .unwrap()
            .completed_loops,
        0
    );

    backend.advance_time(Duration::from_millis(30)).unwrap(); // cycle 1 complete, wrap to frame 0
    assert_eq!(backend.widget_current_image_resource(widget), Some(img1));
    assert_eq!(
        backend
            .widget_animation_state(widget)
            .unwrap()
            .completed_loops,
        1
    );
    assert!(!backend.widget_animation_state(widget).unwrap().finished);
    assert!(backend.animation_finished_events().is_empty());

    // Cycle 2: 50 ms total
    backend.advance_time(Duration::from_millis(20)).unwrap(); // frame 1
    assert_eq!(backend.widget_current_image_resource(widget), Some(img2));

    backend.advance_time(Duration::from_millis(30)).unwrap(); // cycle 2 complete -> finished!
    let state = backend.widget_animation_state(widget).unwrap();
    assert_eq!(state.completed_loops, 2);
    assert!(state.finished);
    assert!(!state.playing);
    assert_eq!(backend.animation_finished_events(), &[widget]);

    // Draining finished events works
    let drained = backend.take_animation_finished_events();
    assert_eq!(drained, vec![widget]);
    assert!(backend.animation_finished_events().is_empty());
}

#[test]
fn animated_image_infinite_loop_continues_without_finishing() {
    let mut backend = MockBackend::default();

    let img1 = create_rgba_resource(&mut backend, 1, 1);
    let img2 = create_rgba_resource(&mut backend, 2, 2);

    let anim_data = AnimationData::new(
        vec![
            AnimationFrame::new(img1, Duration::from_millis(25)).unwrap(),
            AnimationFrame::new(img2, Duration::from_millis(25)).unwrap(),
        ],
        LoopCount::Infinite,
    )
    .unwrap();

    let anim_id = backend.load_animation_resource(&anim_data).unwrap();

    let widget = create_test_widget(&mut backend, 102, WidgetKind::Image);
    backend.show(widget).unwrap();
    backend.set_image_animation(widget, Some(anim_id)).unwrap();

    // Advance 5 cycles (250 ms)
    backend.advance_time(Duration::from_millis(250)).unwrap();
    let state = backend.widget_animation_state(widget).unwrap();
    assert_eq!(state.completed_loops, 5);
    assert!(state.playing);
    assert!(!state.finished);
    assert!(backend.animation_finished_events().is_empty());
}

#[test]
fn animated_image_manual_start_and_stop_controls() {
    let mut backend = MockBackend::default();

    let img1 = create_rgba_resource(&mut backend, 1, 10);
    let img2 = create_rgba_resource(&mut backend, 2, 20);

    let anim_data = AnimationData::new(
        vec![
            AnimationFrame::new(img1, Duration::from_millis(50)).unwrap(),
            AnimationFrame::new(img2, Duration::from_millis(50)).unwrap(),
        ],
        LoopCount::Count(1),
    )
    .unwrap();

    let anim_id = backend.load_animation_resource(&anim_data).unwrap();
    let widget = create_test_widget(&mut backend, 103, WidgetKind::Image);
    backend.show(widget).unwrap();
    backend.set_image_animation(widget, Some(anim_id)).unwrap();

    // Advance 50 ms -> frame 1
    backend.advance_time(Duration::from_millis(50)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img2));

    // Stop animation -> resets to frame 0 and pauses
    backend.stop_image_animation(widget).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img1));
    let state = backend.widget_animation_state(widget).unwrap();
    assert_eq!(state.current_frame, 0);
    assert!(!state.playing);

    // Advancing time while stopped does nothing
    backend.advance_time(Duration::from_millis(200)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img1));

    // Restart animation -> starts from frame 0
    backend.start_image_animation(widget).unwrap();
    let restarted = backend.widget_animation_state(widget).unwrap();
    assert_eq!(restarted.current_frame, 0);
    assert!(restarted.playing);

    // Advances to frame 1 after 50 ms
    backend.advance_time(Duration::from_millis(50)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img2));
}

#[test]
fn animated_image_pause_on_hide_and_resume_on_show_continuity() {
    let mut backend = MockBackend::default();

    let img1 = create_rgba_resource(&mut backend, 1, 1);
    let img2 = create_rgba_resource(&mut backend, 2, 2);

    let anim_data = AnimationData::new(
        vec![
            AnimationFrame::new(img1, Duration::from_millis(100)).unwrap(),
            AnimationFrame::new(img2, Duration::from_millis(100)).unwrap(),
        ],
        LoopCount::Infinite,
    )
    .unwrap();

    let anim_id = backend.load_animation_resource(&anim_data).unwrap();
    let widget = create_test_widget(&mut backend, 104, WidgetKind::Image);
    backend.show(widget).unwrap();
    backend.set_image_animation(widget, Some(anim_id)).unwrap();

    // Advance 30 ms into frame 0 (70 ms remaining)
    backend.advance_time(Duration::from_millis(30)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img1));

    // Hide widget: pauses playback with 70 ms remaining
    backend.hide(widget).unwrap();
    let state = backend.widget_animation_state(widget).unwrap();
    assert!(state.paused);
    assert_eq!(state.remaining_in_frame, Some(Duration::from_millis(70)));

    // Virtual clock advances by 1000 ms while hidden: playback MUST NOT advance
    backend.advance_time(Duration::from_millis(1000)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img1));
    assert_eq!(
        backend
            .widget_animation_state(widget)
            .unwrap()
            .current_frame,
        0
    );

    // Show widget: resumes playback with exact continuity
    backend.show(widget).unwrap();
    let resumed = backend.widget_animation_state(widget).unwrap();
    assert!(!resumed.paused);
    assert!(resumed.playing);

    // Advance 69 ms: still frame 0 (1 ms remaining of the 70 ms)
    backend.advance_time(Duration::from_millis(69)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img1));

    // Advance 1 ms (completing exactly 70 ms after show): advances to frame 1!
    backend.advance_time(Duration::from_millis(1)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img2));
    assert_eq!(
        backend
            .widget_animation_state(widget)
            .unwrap()
            .current_frame,
        1
    );
}

#[test]
fn animated_image_set_while_hidden_starts_paused() {
    let mut backend = MockBackend::default();

    let img1 = create_rgba_resource(&mut backend, 1, 1);
    let img2 = create_rgba_resource(&mut backend, 2, 2);

    let anim_data = AnimationData::new(
        vec![
            AnimationFrame::new(img1, Duration::from_millis(50)).unwrap(),
            AnimationFrame::new(img2, Duration::from_millis(50)).unwrap(),
        ],
        LoopCount::Infinite,
    )
    .unwrap();

    let anim_id = backend.load_animation_resource(&anim_data).unwrap();
    let widget = create_test_widget(&mut backend, 105, WidgetKind::Image);
    // Do NOT show widget; set animation while hidden
    backend.set_image_animation(widget, Some(anim_id)).unwrap();

    let state = backend.widget_animation_state(widget).unwrap();
    assert!(state.paused);
    assert_eq!(backend.widget_current_image_resource(widget), Some(img1));

    // Advance time: still frame 0
    backend.advance_time(Duration::from_millis(200)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img1));

    // Show widget: countdown starts now
    backend.show(widget).unwrap();
    assert!(!backend.widget_animation_state(widget).unwrap().paused);

    backend.advance_time(Duration::from_millis(50)).unwrap();
    assert_eq!(backend.widget_current_image_resource(widget), Some(img2));
}

#[test]
fn animated_image_cleanup_on_widget_remove() {
    let mut backend = MockBackend::default();

    let img1 = create_rgba_resource(&mut backend, 1, 1);
    let anim_data = AnimationData::new(
        vec![AnimationFrame::new(img1, Duration::from_millis(50)).unwrap()],
        LoopCount::Infinite,
    )
    .unwrap();

    let anim_id = backend.load_animation_resource(&anim_data).unwrap();
    let widget = create_test_widget(&mut backend, 106, WidgetKind::Image);
    backend.show(widget).unwrap();
    backend.set_image_animation(widget, Some(anim_id)).unwrap();

    assert!(backend.widget_animation_state(widget).is_some());
    assert_eq!(backend.widget_current_image_resource(widget), Some(img1));

    // Remove widget
    backend.remove(widget).unwrap();

    assert!(backend.widget_animation_state(widget).is_none());
    assert_eq!(backend.widget_current_image_resource(widget), None);
}

#[test]
fn animated_image_release_resource_stops_active_playback() {
    let mut backend = MockBackend::default();

    let img1 = create_rgba_resource(&mut backend, 1, 1);
    let anim_data = AnimationData::new(
        vec![AnimationFrame::new(img1, Duration::from_millis(50)).unwrap()],
        LoopCount::Infinite,
    )
    .unwrap();

    let anim_id = backend.load_animation_resource(&anim_data).unwrap();
    let widget = create_test_widget(&mut backend, 107, WidgetKind::Image);
    backend.show(widget).unwrap();
    backend.set_image_animation(widget, Some(anim_id)).unwrap();

    // Release resource
    backend.release_animation_resource(anim_id).unwrap();

    assert!(backend.animation_resource(anim_id).is_none());
    assert!(backend.widget_animation_state(widget).is_none());
    assert_eq!(backend.widget_current_image_resource(widget), None);

    // Releasing again returns error
    assert_eq!(
        backend.release_animation_resource(anim_id),
        Err(GuiError::Backend(format!(
            "Animation resource not found: {}",
            anim_id.0
        )))
    );
}

#[test]
fn animated_image_pre_decoded_frame_validation() {
    let mut backend = MockBackend::default();

    // Reference non-existent ImageResourceId(999)
    let anim_data = AnimationData::new(
        vec![AnimationFrame::new(ImageResourceId(999), Duration::from_millis(50)).unwrap()],
        LoopCount::Infinite,
    )
    .unwrap();

    assert_eq!(
        backend.load_animation_resource(&anim_data),
        Err(GuiError::Backend(
            "Image resource not found: 999".to_owned()
        ))
    );
}

#[test]
fn animated_image_typed_capability_refusals() {
    let mut backend = MockBackend::default();

    // 1. Encoded animation decode gate
    assert_eq!(
        backend.decode_animation_resource(&[0x47, 0x49, 0x46]),
        Err(GuiError::UnsupportedCapability(
            "animation_decode".to_owned()
        ))
    );

    // 2. Default capabilities: image_animation is true, animation_decode is false
    let caps = backend.image_resource_capabilities();
    assert!(caps.rgba);
    assert!(caps.image_animation);
    assert!(!caps.animation_decode);

    // 3. Override image_animation to false
    backend.set_image_resource_capabilities(ImageResourceCapabilities {
        rgba: true,
        image_animation: false,
        animation_decode: false,
    });

    let img1 = create_rgba_resource(&mut backend, 1, 1);
    let anim_data = AnimationData::new(
        vec![AnimationFrame::new(img1, Duration::from_millis(50)).unwrap()],
        LoopCount::Infinite,
    )
    .unwrap();

    assert_eq!(
        backend.load_animation_resource(&anim_data),
        Err(GuiError::UnsupportedCapability(
            "image_animation".to_owned()
        ))
    );

    let widget = create_test_widget(&mut backend, 108, WidgetKind::Image);
    assert_eq!(
        backend.set_image_animation(widget, Some(AnimationResourceId(1))),
        Err(GuiError::UnsupportedCapability(
            "image_animation".to_owned()
        ))
    );
    assert_eq!(
        backend.start_image_animation(widget),
        Err(GuiError::UnsupportedCapability(
            "image_animation".to_owned()
        ))
    );
    assert_eq!(
        backend.stop_image_animation(widget),
        Err(GuiError::UnsupportedCapability(
            "image_animation".to_owned()
        ))
    );
}

#[test]
fn animated_image_rejects_non_image_widgets() {
    let mut backend = MockBackend::default();

    let img1 = create_rgba_resource(&mut backend, 1, 1);
    let anim_data = AnimationData::new(
        vec![AnimationFrame::new(img1, Duration::from_millis(50)).unwrap()],
        LoopCount::Infinite,
    )
    .unwrap();
    let anim_id = backend.load_animation_resource(&anim_data).unwrap();

    let btn = create_test_widget(&mut backend, 200, WidgetKind::Button);

    assert_eq!(
        backend.set_image_animation(btn, Some(anim_id)),
        Err(GuiError::UnsupportedWidget("set_image_source"))
    );
    assert_eq!(
        backend.start_image_animation(btn),
        Err(GuiError::UnsupportedWidget("set_image_source"))
    );
    assert_eq!(
        backend.stop_image_animation(btn),
        Err(GuiError::UnsupportedWidget("set_image_source"))
    );
}

#[test]
fn animated_image_rejects_missing_widget_or_animation() {
    let mut backend = MockBackend::default();

    let widget = WidgetId(300);
    assert_eq!(
        backend.set_image_animation(widget, Some(AnimationResourceId(1))),
        Err(GuiError::WidgetNotFound(300))
    );

    let _ = create_test_widget(&mut backend, 300, WidgetKind::Image);
    assert_eq!(
        backend.set_image_animation(widget, Some(AnimationResourceId(999))),
        Err(GuiError::Backend(
            "Animation resource not found: 999".to_owned()
        ))
    );

    assert_eq!(
        backend.start_image_animation(widget),
        Err(GuiError::Backend(
            "No animation assigned to widget: 300".to_owned()
        ))
    );
    assert_eq!(
        backend.stop_image_animation(widget),
        Err(GuiError::Backend(
            "No animation assigned to widget: 300".to_owned()
        ))
    );
}
