//! Чистые решения приложения: ожидание отпускания, повторы ошибок, шкала записи.

use std::time::Duration;

use voice_bridge::app::policy::{
    Deferred, RELEASE_TIMEOUT, RepeatedError, Wait, catch_panic, extends_timeout, is_hotkey_part,
    release_wait, watched_inputs,
};
use voice_bridge::audio::{level_of, smooth_level};
use voice_bridge::hotkey::Input;
use voice_bridge::overlay::{OverlayState, fresh_levels};

const F9: Input = Input::Key(0x78);
const LCTRL: Input = Input::Key(0xA2);
const RCTRL: Input = Input::Key(0xA3);
/// Общие VK: так модификаторы опрашивает печатающая нить.
const CTRL: Input = Input::Key(0x11);
const SHIFT: Input = Input::Key(0x10);

// --- A3: вторая диктовка не заставляет первую ждать отпускания клавиши ---

#[test]
fn text_waits_for_the_hotkey_and_modifiers_after_a_single_recording() {
    let watched = watched_inputs(&[F9], false);
    assert!(watched.contains(&F9));
    assert!(watched.contains(&CTRL));
    assert!(watched.contains(&SHIFT));
}

#[test]
fn text_does_not_wait_for_the_hotkey_held_for_the_next_recording() {
    let watched = watched_inputs(&[LCTRL, F9], true);
    assert!(!watched.contains(&F9), "F9 зажата для новой записи");
    assert!(
        watched.contains(&LCTRL) && watched.contains(&CTRL),
        "модификатор клавиши диктовки ждём: иначе Enter уйдёт как Ctrl+Enter"
    );
    assert!(
        watched.contains(&SHIFT),
        "посторонний модификатор по-прежнему ждём"
    );
}

#[test]
fn text_waits_for_the_right_ctrl_held_for_the_next_recording() {
    let watched = watched_inputs(&[RCTRL], true);
    assert!(watched.contains(&RCTRL));
    assert!(watched.contains(&CTRL));
}

#[test]
fn hotkey_modifiers_held_for_a_new_recording_are_not_a_timeout() {
    assert!(is_hotkey_part(&[RCTRL], RCTRL));
    assert!(
        is_hotkey_part(&[RCTRL], CTRL),
        "общий VK Ctrl — та же клавиша"
    );
    assert!(!is_hotkey_part(&[RCTRL], SHIFT));
}

#[test]
fn timeout_is_extended_only_while_the_second_recording_runs() {
    let down = |_| false;
    assert!(extends_timeout(&[RCTRL], &[RCTRL, CTRL], true, down));
    assert!(
        !extends_timeout(&[RCTRL], &[RCTRL, CTRL], false, down),
        "вторая запись уже кончилась: обычные 30 с"
    );
}

#[test]
fn timeout_is_not_extended_by_a_foreign_modifier_or_the_other_ctrl_side() {
    // зажат правый Ctrl (общий VK 0x11 виден), а клавиша диктовки — левый
    let right_down = |input| input == RCTRL;
    assert!(!extends_timeout(&[LCTRL, F9], &[CTRL], true, right_down));
    assert!(extends_timeout(&[LCTRL, F9], &[CTRL], true, |i| i == LCTRL));
    assert!(extends_timeout(&[CTRL, F9], &[CTRL], true, right_down));
    assert!(!extends_timeout(&[RCTRL], &[RCTRL, SHIFT], true, |_| false));
}

#[test]
fn release_wait_gives_up_only_after_the_timeout() {
    assert_eq!(release_wait(false, Duration::ZERO), Wait::Type);
    assert_eq!(release_wait(true, Duration::from_secs(1)), Wait::Again);
    assert_eq!(release_wait(true, RELEASE_TIMEOUT), Wait::Again);
    assert_eq!(
        release_wait(true, RELEASE_TIMEOUT + Duration::from_millis(1)),
        Wait::GiveUp
    );
}

// --- A10: одна и та же ошибка — одно уведомление ---

#[test]
fn the_same_load_error_is_reported_once_until_it_clears() {
    let mut errors = RepeatedError::default();
    assert!(errors.is_new("нет модели"));
    assert!(!errors.is_new("нет модели"));
    assert!(errors.is_new("нет onnxruntime.dll"));
    errors.clear();
    assert!(errors.is_new("нет onnxruntime.dll"));
}

// --- A9: сообщение не вытесняет идущую запись ---

#[test]
fn message_during_a_recording_waits_for_its_end() {
    let mut deferred = Deferred::default();
    assert_eq!(deferred.offer("Скопировано".into(), true), None);
    assert_eq!(deferred.take().as_deref(), Some("Скопировано"));
    assert_eq!(deferred.take(), None);
    assert_eq!(
        deferred.offer("Скопировано".into(), false).as_deref(),
        Some("Скопировано")
    );
    assert_eq!(deferred.take(), None);
}

// --- A6: паника не убивает нить ---

#[test]
fn a_panic_becomes_an_error_and_the_next_call_works() {
    let failed: Result<(), String> = catch_panic(|| panic!("сбой модели"));
    assert_eq!(failed, Err("сбой модели".to_string()));
    assert_eq!(catch_panic(|| 7), Ok(7));
}

// --- S3: шкала записи ---

#[test]
fn quiet_speech_moves_the_scale() {
    // -70 дБ и тише — ноль, -10 дБ и громче — единица, -40 дБ — посередине
    assert_eq!(level_of(0.0), 0.0);
    assert_eq!(level_of(10f32.powf(-70.0 / 20.0) * 0.5), 0.0);
    assert!((level_of(10f32.powf(-40.0 / 20.0)) - 0.5).abs() < 0.01);
    assert_eq!(level_of(10f32.powf(-10.0 / 20.0)), 1.0);
    // тихая речь около -50 дБ раньше (граница -55) едва заметна
    assert!(level_of(10f32.powf(-50.0 / 20.0)) > 0.3);
}

#[test]
fn scale_rises_fast_and_falls_slowly() {
    let up = smooth_level(0.0, 1.0);
    assert!(up >= 0.6, "атака быстрая: {up}");
    let down = 1.0 - smooth_level(1.0, 0.0);
    assert!(down <= 0.25, "спад медленный: {down}");
    assert_eq!(smooth_level(0.5, 0.5), 0.5);
}

// --- M11: новая запись начинает шкалу с нуля ---

#[test]
fn a_new_recording_after_the_pause_starts_the_scale_from_zero() {
    let rec = OverlayState::Recording { level: 0.4 };
    // идёт та же запись
    assert!(!fresh_levels(&rec, false, &rec));
    // пилюля гаснет, а в состоянии ещё лежит прошлая запись
    assert!(fresh_levels(&rec, true, &rec));
    // до записи было другое
    assert!(fresh_levels(&OverlayState::Processing, false, &rec));
    // не запись — шкала ни при чём
    assert!(!fresh_levels(&rec, true, &OverlayState::Processing));
}
