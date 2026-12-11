use std::time::Duration;

use voice_bridge::hotkey::{
    Action, Capture, CaptureOutcome, Hotkey, Input, InputEvent, MouseButton, Recognizer, Verdict,
};

const BACKSPACE: u16 = 0x08;
const ESC: u16 = 0x1B;
const SPACE: u16 = 0x20;
const A: u16 = 0x41;
const C: u16 = 0x43;
const S: u16 = 0x53;
const LWIN: u16 = 0x5B;
const F9: u16 = 0x78;
const LSHIFT: u16 = 0xA0;
const LCTRL: u16 = 0xA2;
const RCTRL: u16 = 0xA3;
const LALT: u16 = 0xA4;

const LEFT: Input = Input::Mouse(MouseButton::Left);
const X1: Input = Input::Mouse(MouseButton::X1);

fn key(vk: u16) -> Input {
    Input::Key(vk)
}

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

fn recognizer(parts: &[Input]) -> Recognizer {
    Recognizer::new(Hotkey(parts.to_vec()))
}

fn down(r: &mut Recognizer, input: Input, at: u64) -> Verdict {
    r.on_input(InputEvent {
        input,
        down: true,
        at: ms(at),
    })
}

fn up(r: &mut Recognizer, input: Input, at: u64) -> Verdict {
    r.on_input(InputEvent {
        input,
        down: false,
        at: ms(at),
    })
}

#[track_caller]
fn passes(verdict: Verdict, actions: &[Action]) {
    assert_eq!(
        (verdict.swallow, verdict.actions),
        (false, actions.to_vec())
    );
}

#[track_caller]
fn swallows(verdict: Verdict, actions: &[Action]) {
    assert_eq!((verdict.swallow, verdict.actions), (true, actions.to_vec()));
}

#[test]
fn holding_a_modifier_records_and_release_stops() {
    let mut r = recognizer(&[key(RCTRL)]);
    passes(down(&mut r, key(RCTRL), 0), &[Action::Start]);
    // автоповтор
    passes(down(&mut r, key(RCTRL), 30), &[]);
    passes(up(&mut r, key(RCTRL), 2000), &[Action::Stop]);
    passes(down(&mut r, key(RCTRL), 3000), &[Action::Start]);
}

#[test]
fn unrelated_keys_pass_through() {
    let mut r = recognizer(&[key(RCTRL)]);
    passes(down(&mut r, key(A), 0), &[]);
    passes(up(&mut r, key(A), 10), &[]);
    passes(down(&mut r, key(LCTRL), 20), &[]);
    passes(down(&mut r, key(C), 30), &[]);
}

#[test]
fn single_function_key_is_swallowed_with_its_repeats() {
    let mut r = recognizer(&[key(F9)]);
    swallows(down(&mut r, key(F9), 0), &[Action::Start]);
    swallows(down(&mut r, key(F9), 40), &[]);
    swallows(up(&mut r, key(F9), 900), &[Action::Stop]);
}

#[test]
fn combination_starts_when_all_parts_are_held_and_stops_on_any_release() {
    let mut r = recognizer(&[key(LCTRL), key(SPACE)]);
    passes(down(&mut r, key(LCTRL), 0), &[]);
    swallows(down(&mut r, key(SPACE), 100), &[Action::Start]);
    swallows(down(&mut r, key(SPACE), 140), &[]);
    passes(up(&mut r, key(LCTRL), 900), &[Action::Stop]);
    swallows(up(&mut r, key(SPACE), 950), &[]);
    // один пробел по-прежнему печатается
    passes(down(&mut r, key(SPACE), 1000), &[]);
    passes(up(&mut r, key(SPACE), 1050), &[]);
}

#[test]
fn combination_in_reverse_order_passes_the_modifier() {
    let mut r = recognizer(&[key(LCTRL), X1]);
    passes(down(&mut r, X1, 0), &[]);
    passes(down(&mut r, key(LCTRL), 50), &[Action::Start]);
    passes(up(&mut r, X1, 600), &[Action::Stop]);
}

#[test]
fn modifier_hotkey_is_silently_cancelled_by_another_key() {
    let mut r = recognizer(&[key(RCTRL)]);
    down(&mut r, key(RCTRL), 0);
    passes(down(&mut r, key(C), 100), &[Action::Cancel]);
    passes(up(&mut r, key(C), 150), &[]);
    passes(down(&mut r, key(RCTRL), 160), &[]);
    passes(up(&mut r, key(RCTRL), 200), &[]);
    passes(down(&mut r, key(RCTRL), 300), &[Action::Start]);
}

#[test]
fn modifier_hotkey_is_cancelled_by_a_click_and_ignored_inside_another_chord() {
    let mut r = recognizer(&[key(RCTRL)]);
    down(&mut r, key(RCTRL), 0);
    passes(down(&mut r, LEFT, 100), &[Action::Cancel]);
    up(&mut r, LEFT, 150);
    up(&mut r, key(RCTRL), 200);

    passes(down(&mut r, key(LSHIFT), 300), &[]);
    passes(down(&mut r, key(RCTRL), 350), &[]);
}

#[test]
fn escape_cancels_and_does_not_reach_the_application() {
    let mut r = recognizer(&[key(RCTRL)]);
    down(&mut r, key(RCTRL), 0);
    swallows(down(&mut r, key(ESC), 500), &[Action::Cancel]);
    swallows(up(&mut r, key(ESC), 560), &[]);
    passes(up(&mut r, key(RCTRL), 700), &[]);
    // без записи Esc обычный
    passes(down(&mut r, key(ESC), 800), &[]);
}

#[test]
fn short_press_of_a_printing_key_is_replayed() {
    for input in [key(A), key(SPACE), key(BACKSPACE), LEFT] {
        let mut r = recognizer(&[input]);
        swallows(down(&mut r, input, 0), &[]);
        assert_eq!(r.deadline(), Some(ms(350)));
        passes(r.on_tick(ms(340)), &[]);
        swallows(up(&mut r, input, 349), &[Action::Replay(input)]);
        assert_eq!(r.deadline(), None);
    }
}

#[test]
fn side_button_starts_immediately() {
    for input in [X1, Input::Mouse(MouseButton::X2)] {
        let mut r = recognizer(&[input]);
        swallows(down(&mut r, input, 0), &[Action::Start]);
        assert_eq!(r.deadline(), None);
        swallows(up(&mut r, input, 150), &[Action::Stop]);
    }
}

#[test]
fn long_press_of_a_printing_key_records() {
    let mut r = recognizer(&[key(A)]);
    swallows(down(&mut r, key(A), 1000), &[]);
    passes(r.on_tick(ms(1350)), &[Action::Start]);
    assert_eq!(r.deadline(), None);
    swallows(down(&mut r, key(A), 1400), &[]);
    swallows(up(&mut r, key(A), 3000), &[Action::Stop]);
}

#[test]
fn typing_over_a_pending_key_keeps_the_order() {
    let mut r = recognizer(&[key(A)]);
    down(&mut r, key(A), 0);
    swallows(
        down(&mut r, key(S), 80),
        &[Action::Press(key(A)), Action::Press(key(S))],
    );
    // нажатия уже отданы приложению, отпускания проходят сами
    passes(up(&mut r, key(A), 120), &[]);
    passes(up(&mut r, key(S), 130), &[]);
    passes(r.on_tick(ms(500)), &[]);
}

#[test]
fn single_key_with_a_modifier_held_is_an_ordinary_shortcut() {
    let mut r = recognizer(&[key(C)]);
    passes(down(&mut r, key(LCTRL), 0), &[]);
    passes(down(&mut r, key(C), 50), &[]);
    passes(up(&mut r, key(C), 600), &[]);
}

#[test]
fn dragging_with_the_left_button_does_not_record() {
    let mut r = recognizer(&[LEFT]);
    swallows(down(&mut r, LEFT, 0), &[]);
    // дрожание руки перетаскиванием не считается
    passes(r.on_move(2, -3, ms(50)), &[]);
    passes(r.on_move(12, 0, ms(100)), &[Action::Press(LEFT)]);
    passes(r.on_tick(ms(400)), &[]);
    passes(up(&mut r, LEFT, 900), &[]);
}

#[test]
fn win_and_alt_are_masked_so_no_menu_opens() {
    let mut r = recognizer(&[key(LWIN)]);
    passes(down(&mut r, key(LWIN), 0), &[Action::Start, Action::Mask]);

    let mut r = recognizer(&[key(LALT), key(SPACE)]);
    down(&mut r, key(LALT), 0);
    swallows(down(&mut r, key(SPACE), 50), &[Action::Start, Action::Mask]);
}

#[test]
fn wheel_toggles_recording() {
    let mut r = recognizer(&[Input::WheelUp]);
    swallows(down(&mut r, Input::WheelUp, 0), &[Action::Start]);
    // один прокрут из нескольких щелчков считается один раз
    swallows(down(&mut r, Input::WheelUp, 100), &[]);
    swallows(down(&mut r, Input::WheelUp, 250), &[]);
    passes(down(&mut r, Input::WheelDown, 1000), &[]);
    swallows(down(&mut r, Input::WheelUp, 2000), &[Action::Stop]);
    // с зажатым Ctrl это обычная прокрутка
    down(&mut r, key(LCTRL), 3000);
    passes(down(&mut r, Input::WheelUp, 3100), &[]);
}

#[test]
fn wheel_combination_needs_the_other_parts_but_not_their_holding() {
    let mut r = recognizer(&[key(LCTRL), Input::WheelDown]);
    passes(down(&mut r, Input::WheelDown, 0), &[]);
    down(&mut r, key(LCTRL), 500);
    swallows(down(&mut r, Input::WheelDown, 600), &[Action::Start]);
    passes(up(&mut r, key(LCTRL), 700), &[]);
    down(&mut r, key(LCTRL), 1500);
    swallows(down(&mut r, Input::WheelDown, 1600), &[Action::Stop]);
}

#[test]
fn escape_cancels_wheel_recording() {
    let mut r = recognizer(&[Input::WheelUp]);
    down(&mut r, Input::WheelUp, 0);
    swallows(down(&mut r, key(ESC), 500), &[Action::Cancel]);
    swallows(down(&mut r, Input::WheelUp, 1000), &[Action::Start]);
}

#[test]
fn reset_ends_recording_but_still_swallows_the_release() {
    let mut r = recognizer(&[key(F9)]);
    down(&mut r, key(F9), 0);
    r.reset();
    swallows(up(&mut r, key(F9), 100), &[]);
    swallows(down(&mut r, key(F9), 200), &[Action::Start]);
}

#[test]
fn lost_release_is_forgotten() {
    let mut r = recognizer(&[key(RCTRL)]);
    down(&mut r, key(A), 0);
    // отпускание A не дошло (окно администратора, блокировка экрана)
    r.forget(key(A));
    passes(down(&mut r, key(RCTRL), 100), &[Action::Start]);
}

struct Assigning(Capture);

impl Assigning {
    fn event(&mut self, input: Input, down: bool, at: u64) -> (bool, Option<CaptureOutcome>) {
        let verdict = self.0.on_input(InputEvent {
            input,
            down,
            at: ms(at),
        });
        (verdict.swallow, verdict.outcome)
    }
}

fn assigned(parts: &[Input]) -> Option<CaptureOutcome> {
    Some(CaptureOutcome::Assigned(Hotkey(parts.to_vec())))
}

#[test]
fn capture_takes_everything_held_at_the_first_release() {
    let mut c = Assigning(Capture::new(ms(0)));
    assert_eq!(c.event(key(LCTRL), true, 10), (true, None));
    assert_eq!(c.event(X1, true, 20), (true, None));
    assert_eq!(c.event(X1, true, 25), (true, None));
    assert_eq!(
        c.event(key(LCTRL), false, 100),
        (true, assigned(&[key(LCTRL), X1]))
    );
    assert!(!c.0.is_finished(), "боковая кнопка ещё зажата");
    assert_eq!(c.event(X1, false, 120), (true, None));
    assert!(c.0.is_finished());
}

#[test]
fn capture_takes_the_wheel_at_once() {
    let mut c = Assigning(Capture::new(ms(0)));
    c.event(key(LSHIFT), true, 10);
    assert_eq!(
        c.event(Input::WheelUp, true, 20),
        (true, assigned(&[key(LSHIFT), Input::WheelUp]))
    );
}

#[test]
fn capture_lets_releases_of_earlier_presses_through() {
    // меню закрыли щелчком или Enter, отпускание пришло уже во время захвата
    let mut c = Assigning(Capture::new(ms(0)));
    assert_eq!(c.event(LEFT, false, 5), (false, None));
    assert_eq!(c.event(LEFT, true, 500), (true, None));
    assert_eq!(c.event(LEFT, false, 600), (true, assigned(&[LEFT])));
}

#[test]
fn capture_is_cancelled_by_escape_or_ten_idle_seconds() {
    let mut c = Assigning(Capture::new(ms(0)));
    assert_eq!(
        c.event(key(ESC), true, 100),
        (true, Some(CaptureOutcome::Cancelled))
    );
    assert_eq!(c.event(key(ESC), false, 150), (true, None));
    assert!(c.0.is_finished());

    let mut c = Capture::new(ms(1000));
    assert_eq!(c.deadline(), Some(ms(11_000)));
    assert_eq!(c.on_tick(ms(10_999)), None);
    assert_eq!(c.on_tick(ms(11_000)), Some(CaptureOutcome::Cancelled));
    assert!(c.is_finished());
}

#[test]
fn hotkeys_are_named_for_the_user() {
    let name = |parts: &[Input]| Hotkey(parts.to_vec()).to_string();
    assert_eq!(name(&[key(RCTRL)]), "Правый Ctrl");
    assert_eq!(name(&[key(LCTRL), key(SPACE)]), "Левый Ctrl + Пробел");
    assert_eq!(name(&[key(A), Input::WheelUp]), "A + Колесо вверх");
    assert_eq!(name(&[X1]), "Боковая кнопка мыши 1");
    assert_eq!(name(&[key(F9)]), "F9");
}

#[test]
fn capture_with_a_lost_release_ends_ten_seconds_after_the_last_event() {
    // Ctrl+Alt+Del или Win+L: отпускание не дошло до хука
    let mut c = Assigning(Capture::new(ms(0)));
    assert_eq!(c.event(key(LCTRL), true, 1_000), (true, None));
    assert_eq!(c.event(key(LALT), true, 1_200), (true, None));
    assert_eq!(c.0.deadline(), Some(ms(11_200)));
    assert_eq!(c.0.on_tick(ms(11_199)), None);
    assert_eq!(c.0.on_tick(ms(11_200)), Some(CaptureOutcome::Cancelled));
    assert!(c.0.is_finished(), "захват убран и больше не глотает ввод");
}

#[test]
fn capture_forgets_a_press_whose_release_was_lost_after_the_result() {
    let mut c = Assigning(Capture::new(ms(0)));
    c.event(key(LCTRL), true, 10);
    c.event(X1, true, 20);
    assert_eq!(
        c.event(key(LCTRL), false, 100),
        (true, assigned(&[key(LCTRL), X1]))
    );
    assert!(!c.0.is_finished());
    // отпускание боковой кнопки потерялось
    assert_eq!(c.0.deadline(), Some(ms(10_100)));
    assert_eq!(c.0.on_tick(ms(10_100)), None);
    assert!(c.0.is_finished());
}

#[test]
fn capture_exposes_what_is_held_as_events_arrive() {
    let mut c = Assigning(Capture::new(ms(0)));
    assert!(c.0.held().is_empty());
    c.event(key(LCTRL), true, 10);
    c.event(key(LALT), true, 20);
    assert_eq!(c.0.held(), [key(LCTRL), key(LALT)]);
    let names: Vec<String> = voice_bridge::overlay::key_names(c.0.held());
    assert_eq!(names, ["Левый Ctrl", "Левый Alt"]);
}
