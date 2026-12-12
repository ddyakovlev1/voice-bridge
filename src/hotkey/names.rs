//! Названия клавиш для пользователя.

use std::fmt;

use super::{Hotkey, Input, MouseButton};
use crate::lang::tr;

fn key_name(vk: u16) -> String {
    let name = match vk {
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0D => "Enter",
        0x10 => "Shift",
        0x11 => "Ctrl",
        0x12 => "Alt",
        0x13 => "Pause",
        0x14 => "Caps Lock",
        0x1B => "Esc",
        0x20 => tr("Пробел", "Space"),
        0x21 => "Page Up",
        0x22 => "Page Down",
        0x23 => "End",
        0x24 => "Home",
        0x25 => tr("Стрелка влево", "Left Arrow"),
        0x26 => tr("Стрелка вверх", "Up Arrow"),
        0x27 => tr("Стрелка вправо", "Right Arrow"),
        0x28 => tr("Стрелка вниз", "Down Arrow"),
        0x2C => "Print Screen",
        0x2D => "Insert",
        0x2E => "Delete",
        0x5B => tr("Левый Win", "Left Win"),
        0x5C => tr("Правый Win", "Right Win"),
        0x5D => tr("Меню", "Menu"),
        0x6A => "Num *",
        0x6B => "Num +",
        0x6D => "Num -",
        0x6E => "Num .",
        0x6F => "Num /",
        0x90 => "Num Lock",
        0x91 => "Scroll Lock",
        0xA0 => tr("Левый Shift", "Left Shift"),
        0xA1 => tr("Правый Shift", "Right Shift"),
        0xA2 => tr("Левый Ctrl", "Left Ctrl"),
        0xA3 => tr("Правый Ctrl", "Right Ctrl"),
        0xA4 => tr("Левый Alt", "Left Alt"),
        0xA5 => tr("Правый Alt", "Right Alt"),
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xC0 => "`",
        0xDB => "[",
        0xDC | 0xE2 => "\\",
        0xDD => "]",
        0xDE => "'",
        0x30..=0x39 | 0x41..=0x5A => return char::from(vk as u8).to_string(),
        0x60..=0x69 => return format!("Num {}", vk - 0x60),
        0x70..=0x87 => return format!("F{}", vk - 0x6F),
        _ => return format!("{} {vk:#04X}", tr("Клавиша", "Key")),
    };
    name.to_string()
}

fn input_name(input: Input) -> String {
    match input {
        Input::Key(vk) => key_name(vk),
        Input::Mouse(MouseButton::Left) => tr("Левая кнопка мыши", "Left Mouse Button").into(),
        Input::Mouse(MouseButton::Right) => tr("Правая кнопка мыши", "Right Mouse Button").into(),
        Input::Mouse(MouseButton::Middle) => {
            tr("Средняя кнопка мыши", "Middle Mouse Button").into()
        }
        Input::Mouse(MouseButton::X1) => tr("Боковая кнопка мыши 1", "Mouse Side Button 1").into(),
        Input::Mouse(MouseButton::X2) => tr("Боковая кнопка мыши 2", "Mouse Side Button 2").into(),
        Input::WheelUp => tr("Колесо вверх", "Wheel Up").into(),
        Input::WheelDown => tr("Колесо вниз", "Wheel Down").into(),
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<String> = self.0.iter().map(|&i| input_name(i)).collect();
        f.write_str(&names.join(" + "))
    }
}
