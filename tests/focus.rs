//! Куда можно печатать: правила по типу элемента в фокусе (коды UI Automation).

use voice_bridge::inject::accepts_text;

const BUTTON: i32 = 50000;
const EDIT: i32 = 50004;
const LIST_ITEM: i32 = 50007;
const LIST: i32 = 50008;
const TEXT: i32 = 50020;
const DOCUMENT: i32 = 50030;
const PANE: i32 = 50033;

#[test]
fn desktop_and_taskbar_have_nowhere_to_type() {
    for control in [None, Some(LIST), Some(LIST_ITEM), Some(PANE), Some(BUTTON)] {
        assert!(!accepts_text(true, control, None), "{control:?}");
    }
    // переименование значка на рабочем столе — обычное поле
    assert!(accepts_text(true, Some(EDIT), Some(false)));
}

#[test]
fn buttons_lists_and_read_only_pages_go_to_clipboard() {
    assert!(!accepts_text(false, Some(BUTTON), None));
    assert!(!accepts_text(false, Some(LIST_ITEM), None));
    assert!(!accepts_text(false, Some(DOCUMENT), Some(true)));
    assert!(!accepts_text(false, Some(EDIT), Some(true)));
}

#[test]
fn fields_and_unknown_elements_are_typed_into() {
    assert!(accepts_text(false, Some(EDIT), Some(false)));
    assert!(accepts_text(false, Some(DOCUMENT), None));
    // терминалы и самодельные редакторы: не уверены — печатаем, как раньше
    assert!(accepts_text(false, Some(TEXT), None));
    assert!(accepts_text(false, Some(PANE), None));
    assert!(accepts_text(false, None, None));
}
