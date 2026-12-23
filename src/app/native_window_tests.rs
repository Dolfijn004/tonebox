use super::*;

// A real Windows message queue owned by this test, not the listener's running window.
// No visible surface, cursor movement, account profile, engine or application restart.
#[cfg(target_os = "windows")]
mod windows {
    use super::*;
    use std::{ffi::c_void, ptr};
    type Hwnd = *mut c_void;
    #[repr(C)]
    #[derive(Default)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: [i32; 2],
        private: u32,
    }
    const NC_DOWN: u32 = 0xA1;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateWindowExW(
            ex: u32,
            class: *const u16,
            name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: Hwnd,
            menu: Hwnd,
            instance: Hwnd,
            param: Hwnd,
        ) -> Hwnd;
        fn DestroyWindow(hwnd: Hwnd) -> i32;
        fn PeekMessageW(msg: *mut Msg, hwnd: Hwnd, min: u32, max: u32, remove: u32) -> i32;
    }
    struct Queue(Hwnd);
    impl Queue {
        fn new() -> Self {
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let name: Vec<u16> = "ToneBox isolated title-bar QA\0".encode_utf16().collect();
            let n = ptr::null_mut();
            let hwnd = unsafe {
                CreateWindowExW(
                    0,
                    class.as_ptr(),
                    name.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    -3isize as Hwnd,
                    n,
                    n,
                    n,
                )
            };
            assert!(!hwnd.is_null(), "cannot create private message-only window");
            Self(hwnd)
        }
        fn take(&self) -> Vec<usize> {
            let mut messages = vec![];
            let mut msg = Msg::default();
            while unsafe { PeekMessageW(&mut msg, self.0, NC_DOWN, NC_DOWN, 1) } != 0 {
                assert_eq!(msg.hwnd, self.0);
                assert_eq!(msg.message, NC_DOWN);
                messages.push(msg.wparam);
            }
            messages
        }
    }
    impl Drop for Queue {
        fn drop(&mut self) {
            unsafe {
                DestroyWindow(self.0);
            }
        }
    }
    fn click(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    }
    fn render(
        ctx: &egui::Context,
        a: &mut TonApp,
        events: Vec<egui::Event>,
        maximized: bool,
    ) -> egui::FullOutput {
        let rect = Rect::from_min_size(egui::Pos2::ZERO, vec2(1120., 720.));
        let mut input = egui::RawInput {
            screen_rect: Some(rect),
            events,
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .maximized = Some(maximized);
        ctx.run_ui(input, |ui| {
            a.workspace_panels(ui);
            a.resize_grips(ctx, rect);
        })
    }
    fn commands(out: &egui::FullOutput) -> &[egui::ViewportCommand] {
        &out.viewport_output[&egui::ViewportId::ROOT].commands
    }
    #[test]
    fn native_message_queue_receives_drag_resize_and_not_ordinary_controls() {
        let q = Queue::new();
        let ctx = egui::Context::default();
        let mut a = TonApp::test_app(&ctx);
        a.hwnd = q.0 as isize;
        a.library_loaded = true;
        render(&ctx, &mut a, vec![], false);
        for (x, y, hit) in [
            (300., 17., 2),
            (1., 1., 13),
            (600., 1., 12),
            (1118., 1., 14),
            (1., 340., 10),
            (1118., 340., 11),
            (1., 718., 16),
            (600., 718., 15),
            (1118., 718., 17),
        ] {
            a.title_press = None;
            let p = pos2(x, y);
            render(&ctx, &mut a, click(p, true), false);
            assert_eq!(
                q.take(),
                vec![hit],
                "wrong or duplicated Win32 hit for {x},{y}"
            );
            render(&ctx, &mut a, click(p, false), false);
            assert!(q.take().is_empty(), "release posted an extra drag");
        }
        // Verify a second ordinary press does not get stuck behind a Rust/winit drag gate.
        // The empty gaps of the one-row top bar drag: left of Home and right of Search.
        for x in [150., 220., 280.] {
            let p = pos2(x, 17.);
            render(&ctx, &mut a, click(p, true), false);
            assert_eq!(q.take(), vec![2]);
            render(&ctx, &mut a, click(p, false), false);
        }
        for (x, y) in [
            (1090., 17.),
            (1048., 17.),
            (1006., 17.),
            (560., 66.),
            (560., 340.),
            (560., 675.),
        ] {
            a.title_press = None;
            let p = pos2(x, y);
            render(&ctx, &mut a, click(p, true), false);
            assert!(
                q.take().is_empty(),
                "ordinary control at {x},{y} triggered native drag"
            );
            // Release elsewhere so the Close button is never activated.
            render(&ctx, &mut a, click(pos2(500., 340.), false), false);
            assert!(q.take().is_empty());
        }
        a.hwnd = 0;
        a.title_press = None;
        render(&ctx, &mut a, click(pos2(300., 17.), true), false);
        assert!(
            q.take().is_empty(),
            "no valid HWND should be a harmless no-op"
        );
    }
    #[test]
    fn double_press_sends_maximize_or_restore_but_never_two_native_moves() {
        let q = Queue::new();
        for maximized in [false, true] {
            let ctx = egui::Context::default();
            let mut a = TonApp::test_app(&ctx);
            a.hwnd = q.0 as isize;
            a.library_loaded = true;
            render(&ctx, &mut a, vec![], maximized);
            let p = pos2(300., 17.);
            render(&ctx, &mut a, click(p, true), maximized);
            assert_eq!(q.take(), vec![2]);
            render(&ctx, &mut a, click(p, false), maximized);
            let out = render(&ctx, &mut a, click(p, true), maximized);
            assert!(
                q.take().is_empty(),
                "double press must not start another move"
            );
            assert!(
                commands(&out)
                    .iter()
                    .any(|c| matches!(c,egui::ViewportCommand::Maximized(v) if *v!=maximized))
            );
            assert!(a.title_press.is_none());
            render(&ctx, &mut a, click(p, false), maximized);
            assert!(q.take().is_empty());
        }
    }
}

#[cfg(not(target_os = "windows"))]
#[test]
fn non_windows_workspace_retains_motion_gated_drag_and_resize() {
    // The Windows-only handle and FFI are absent. An ordinary title-bar press
    // must not immediately start a move on platforms using the original path.
    let ctx = egui::Context::default();
    let mut a = TonApp::test_app(&ctx);
    let rect = Rect::from_min_size(egui::Pos2::ZERO, vec2(1120., 720.));
    let mut frame = |events: Vec<egui::Event>| {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(rect),
                events,
                ..Default::default()
            },
            |ui| {
                a.workspace_panels(ui);
                a.resize_grips(&ctx, rect);
            },
        )
    };
    let pressed = |pos, pressed| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };
    let has = |out: &egui::FullOutput, cmd: egui::ViewportCommand| {
        out.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .contains(&cmd)
    };
    frame(vec![]);
    let p = pos2(300., 17.);
    assert!(!has(
        &frame(pressed(p, true)),
        egui::ViewportCommand::StartDrag
    ));
    assert!(has(
        &frame(vec![egui::Event::PointerMoved(pos2(350., 17.))]),
        egui::ViewportCommand::StartDrag
    ));
    frame(pressed(pos2(350., 17.), false));
    assert!(has(
        &frame(pressed(pos2(1118., 340.), true)),
        egui::ViewportCommand::BeginResize(egui::ResizeDirection::East)
    ));
}
