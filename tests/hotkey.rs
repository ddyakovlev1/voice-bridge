use std::time::Duration;

use voice_bridge::hotkey::{
    Action, Capture, CaptureOutcome, ComboTrigger, Hotkey, Input, InputEvent, MouseButton,
    Recognizer, Verdict, conflicts,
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
    passes(down(&mut r, key(RCTRL), 0), &[Action::Record]);
    // автоповтор
    passes(down(&mut r, key(RCTRL), 30), &[]);
    assert_eq!(r.on_tick(ms(350)).actions, [Action::Reveal]);
    passes(up(&mut r, key(RCTRL), 2000), &[Action::Stop]);
    passes(down(&mut r, key(RCTRL), 3000), &[Action::Record]);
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
    passes(down(&mut r, key(RCTRL), 300), &[Action::Record]);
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
    passes(down(&mut r, key(LWIN), 0), &[Action::Record, Action::Mask]);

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
    passes(down(&mut r, key(RCTRL), 100), &[Action::Record]);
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

// --- клавиша меню: сочетание срабатывает один раз по нажатию ---

const M: u16 = 0x4D;
const DELETE: u16 = 0x2E;

fn combo(parts: &[Input]) -> ComboTrigger {
    ComboTrigger::new(Hotkey(parts.to_vec()))
}

fn press(t: &mut ComboTrigger, input: Input, down: bool, at: u64) -> (bool, bool) {
    let v = t.on_input(InputEvent {
        input,
        down,
        at: ms(at),
    });
    (v.fire, v.swallow)
}

#[test]
fn menu_combo_fires_once_on_last_key_and_swallows_only_it() {
    let mut t = combo(&[key(LCTRL), key(LALT), key(M)]);
    assert_eq!(press(&mut t, key(LCTRL), true, 0), (false, false));
    assert_eq!(press(&mut t, key(LALT), true, 10), (false, false));
    assert_eq!(
        press(&mut t, key(M), true, 20),
        (true, true),
        "срабатывает и глотает M"
    );
    // автоповтор: не срабатывает снова, но по-прежнему скрыт
    assert_eq!(press(&mut t, key(M), true, 60), (false, true));
    assert_eq!(press(&mut t, key(M), true, 90), (false, true));
    assert_eq!(
        press(&mut t, key(M), false, 200),
        (false, true),
        "отпускание M тоже скрыто"
    );
    assert_eq!(
        press(&mut t, key(LALT), false, 210),
        (false, false),
        "модификаторы проходят"
    );
    assert_eq!(press(&mut t, key(LCTRL), false, 220), (false, false));
    // второй раз — снова срабатывает
    press(&mut t, key(LCTRL), true, 300);
    press(&mut t, key(LALT), true, 310);
    assert_eq!(press(&mut t, key(M), true, 320), (true, true));
}

#[test]
fn menu_combo_needs_all_parts_and_no_extra_modifiers() {
    let mut t = combo(&[key(LCTRL), key(M)]);
    assert_eq!(
        press(&mut t, key(M), true, 0),
        (false, false),
        "одна M — просто буква"
    );
    assert_eq!(press(&mut t, key(M), false, 10), (false, false));
    // Ctrl+Shift+M — другое сочетание
    press(&mut t, key(LCTRL), true, 20);
    press(&mut t, key(LSHIFT), true, 30);
    assert_eq!(press(&mut t, key(M), true, 40), (false, false));
    press(&mut t, key(M), false, 50);
    press(&mut t, key(LSHIFT), false, 60);
    assert_eq!(press(&mut t, key(M), true, 70), (true, true));

    // одиночная клавиша при зажатом Ctrl не срабатывает: это Ctrl+F9
    let mut t = combo(&[key(F9)]);
    press(&mut t, key(LCTRL), true, 0);
    assert_eq!(press(&mut t, key(F9), true, 10), (false, false));
    press(&mut t, key(F9), false, 20);
    press(&mut t, key(LCTRL), false, 30);
    assert_eq!(press(&mut t, key(F9), true, 40), (true, true));
}

#[test]
fn menu_combo_reset_forgets_held_keys_and_muted_trigger_stays_silent() {
    let mut t = combo(&[key(LCTRL), key(M)]);
    press(&mut t, key(LCTRL), true, 0);
    t.reset();
    assert_eq!(
        press(&mut t, key(M), true, 10),
        (false, false),
        "Ctrl забыт"
    );
    press(&mut t, key(M), false, 20);

    // во время записи или захвата клавиша меню молчит и ничего не глотает
    let mut t = combo(&[key(F9)]);
    t.set_muted(true);
    assert_eq!(press(&mut t, key(F9), true, 0), (false, false));
    assert_eq!(press(&mut t, key(F9), false, 10), (false, false));
    t.set_muted(false);
    assert_eq!(press(&mut t, key(F9), true, 20), (true, true));
    // замолчал, пока клавиша зажата: отпускание скрыто, как и нажатие
    t.set_muted(true);
    assert_eq!(press(&mut t, key(F9), false, 30), (false, true));
}

#[test]
fn menu_combo_with_win_asks_to_mask_start_menu() {
    let mut t = combo(&[key(LWIN), key(M)]);
    press(&mut t, key(LWIN), true, 0);
    let v = t.on_input(InputEvent {
        input: key(M),
        down: true,
        at: ms(10),
    });
    assert!(v.fire && v.swallow && v.mask);
    let mut t = combo(&[key(LCTRL), key(M)]);
    press(&mut t, key(LCTRL), true, 0);
    let v = t.on_input(InputEvent {
        input: key(M),
        down: true,
        at: ms(10),
    });
    assert!(v.fire && !v.mask);
}

#[test]
fn same_hotkeys_conflict_regardless_of_order() {
    let h = |parts: &[Input]| Hotkey(parts.to_vec());
    assert!(conflicts(&h(&[key(RCTRL)]), &h(&[key(RCTRL)])));
    assert!(conflicts(
        &h(&[key(LCTRL), key(M)]),
        &h(&[key(M), key(LCTRL)])
    ));
    assert!(!conflicts(&h(&[key(LCTRL), key(M)]), &h(&[key(M)])));
    assert!(!conflicts(&h(&[key(RCTRL)]), &h(&[key(LCTRL)])));
    assert!(
        !conflicts(&h(&[]), &h(&[])),
        "пустая клавиша ни с чем не совпадает"
    );
}

#[test]
fn keyboard_capture_ignores_mouse_and_delete_clears() {
    let mut c = Assigning(Capture::keyboard_only(ms(0)));
    assert_eq!(c.event(LEFT, true, 10), (false, None), "мышь проходит мимо");
    assert_eq!(c.event(LEFT, false, 20), (false, None));
    assert_eq!(c.event(Input::WheelUp, true, 30), (false, None));
    assert_eq!(
        c.event(key(DELETE), true, 40),
        (true, Some(CaptureOutcome::Cleared))
    );
    assert_eq!(c.event(key(DELETE), false, 50), (true, None));
    assert!(c.0.is_finished());

    // Ctrl+Delete — обычное сочетание
    let mut c = Assigning(Capture::keyboard_only(ms(0)));
    c.event(key(LCTRL), true, 10);
    assert_eq!(c.event(key(DELETE), true, 20), (true, None));
    assert_eq!(
        c.event(key(DELETE), false, 30),
        (true, assigned(&[key(LCTRL), key(DELETE)]))
    );

    // у клавиши диктовки Delete — обычная клавиша
    let mut c = Assigning(Capture::new(ms(0)));
    c.event(key(DELETE), true, 10);
    assert_eq!(
        c.event(key(DELETE), false, 20),
        (true, assigned(&[key(DELETE)]))
    );
}

// --- правый Ctrl: запись с нажатия, индикатор после порога удержания (K5) ---

#[test]
fn modifier_hotkey_shows_the_indicator_only_after_the_hold_threshold() {
    let mut r = recognizer(&[key(RCTRL)]);
    passes(down(&mut r, key(RCTRL), 0), &[Action::Record]);
    assert_eq!(r.deadline(), Some(ms(350)));
    assert!(r.on_tick(ms(349)).actions.is_empty());
    assert_eq!(r.on_tick(ms(350)).actions, [Action::Reveal]);
    assert_eq!(r.deadline(), None);
    passes(up(&mut r, key(RCTRL), 900), &[Action::Stop]);
}

#[test]
fn modifier_chord_inside_the_threshold_is_cancelled_before_anything_shows() {
    let mut r = recognizer(&[key(RCTRL)]);
    down(&mut r, key(RCTRL), 0);
    // RCtrl+C: до порога индикатора не было, остаётся тихая отмена
    passes(down(&mut r, key(C), 100), &[Action::Cancel]);
    assert_eq!(r.deadline(), None);
    assert!(r.on_tick(ms(400)).actions.is_empty());
}

#[test]
fn short_tap_of_a_modifier_hotkey_is_a_silent_cancel() {
    let mut r = recognizer(&[key(RCTRL)]);
    down(&mut r, key(RCTRL), 0);
    passes(up(&mut r, key(RCTRL), 200), &[Action::Cancel]);
    // отпустили после порога, а таймер ещё не сработал: запись удержана
    down(&mut r, key(RCTRL), 1000);
    passes(
        up(&mut r, key(RCTRL), 1400),
        &[Action::Reveal, Action::Stop],
    );
}

#[test]
fn modifier_hotkey_holding_is_not_idle_and_escape_cancels_it() {
    let mut r = recognizer(&[key(RCTRL)]);
    down(&mut r, key(RCTRL), 0);
    assert!(!r.is_idle());
    swallows(down(&mut r, key(ESC), 100), &[Action::Cancel]);
}

#[test]
fn printing_key_hotkey_still_starts_with_the_indicator() {
    let mut r = recognizer(&[key(F9)]);
    swallows(down(&mut r, key(F9), 0), &[Action::Start]);
    let mut r = recognizer(&[key(A)]);
    down(&mut r, key(A), 0);
    assert_eq!(r.on_tick(ms(350)).actions, [Action::Start]);
}

// --- потерянные отпускания (K4, K12) ---

#[test]
fn hidden_key_with_a_lost_release_does_not_turn_the_next_press_into_a_repeat() {
    let mut r = recognizer(&[key(F9)]);
    swallows(down(&mut r, key(F9), 0), &[Action::Start]);
    // настоящий автоповтор по-прежнему прячется
    swallows(down(&mut r, key(F9), 30), &[]);
    swallows(down(&mut r, key(F9), 530), &[]);
    // отпускание потерялось (Win+L): через минуту это новое нажатие
    swallows(
        down(&mut r, key(F9), 60_000),
        &[Action::Stop, Action::Start],
    );
    swallows(up(&mut r, key(F9), 60_500), &[Action::Stop]);
}

#[test]
fn visible_key_not_held_by_the_system_is_forgotten_by_sync() {
    let mut r = recognizer(&[key(RCTRL)]);
    down(&mut r, key(RCTRL), 0);
    // система больше не считает RCtrl нажатым — отпускание потерялось
    assert_eq!(r.sync(|_| false), [Action::Cancel]);
    passes(down(&mut r, key(RCTRL), 100), &[Action::Record]);
    // клавиша, которую система держит, остаётся
    assert!(r.sync(|_| true).is_empty());
}

#[test]
fn clear_forgets_held_hidden_keys_and_state() {
    let mut r = recognizer(&[key(F9)]);
    down(&mut r, key(F9), 0);
    r.clear();
    assert!(r.is_idle());
    // без clear это был бы автоповтор и запись не началась бы
    swallows(down(&mut r, key(F9), 100), &[Action::Start]);
}

// --- захват: потерянное отпускание и зажатое до начала (K1, K13) ---

#[test]
fn capture_after_the_result_does_not_extend_its_deadline() {
    let mut c = Assigning(Capture::new(ms(0)));
    c.event(key(LCTRL), true, 10);
    c.event(X1, true, 20);
    assert_eq!(
        c.event(key(LCTRL), false, 100),
        (true, assigned(&[key(LCTRL), X1]))
    );
    // отпускание X1 потерялось, пользователь печатает дальше
    c.event(key(A), true, 5_000);
    c.event(key(A), false, 5_100);
    c.event(key(A), true, 9_000);
    assert_eq!(c.0.deadline(), Some(ms(10_100)), "срок не сдвигается");
    assert_eq!(c.0.on_tick(ms(10_100)), None);
    assert!(c.0.is_finished());
}

#[test]
fn capture_ignores_a_key_held_before_it_began() {
    // Enter зажат, чтобы выбрать пункт «Клавиша…»: его автоповторы не назначаются
    let mut c = Assigning(Capture::new(ms(0)).ignoring([key(0x0D)]));
    assert_eq!(c.event(key(0x0D), true, 30), (false, None));
    assert_eq!(c.event(key(0x0D), true, 60), (false, None));
    assert_eq!(c.event(key(F9), true, 100), (true, None));
    assert_eq!(c.event(key(F9), false, 200), (true, assigned(&[key(F9)])));
    assert_eq!(c.event(key(0x0D), false, 300), (false, None));
    // после отпускания Enter — обычная клавиша
    let mut c = Assigning(Capture::new(ms(0)).ignoring([key(0x0D)]));
    c.event(key(0x0D), false, 10);
    c.event(key(0x0D), true, 20);
    assert_eq!(
        c.event(key(0x0D), false, 30),
        (true, assigned(&[key(0x0D)]))
    );
}

// --- клавиша меню: проглоченная клавиша не «забывается» (K8) ---

#[test]
fn menu_combo_sync_keeps_swallowed_keys_and_forgets_lost_visible_ones() {
    let mut t = combo(&[key(LCTRL), key(M)]);
    press(&mut t, key(LCTRL), true, 0);
    assert_eq!(press(&mut t, key(M), true, 10), (true, true));
    // система M не видела (мы её проглотили), поэтому is_down(M) — false
    t.sync(key(A), |_| false);
    assert_eq!(t.held(), [key(M)], "M проглочена и остаётся, Ctrl забыт");
    assert_eq!(
        press(&mut t, key(M), false, 20),
        (false, true),
        "отпускание M по-прежнему скрыто"
    );
}
