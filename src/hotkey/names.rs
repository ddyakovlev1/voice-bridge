//! Названия клавиш для пользователя.

use std::fmt;

use super::{Hotkey, Input, MouseButton};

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
        0x20 => "Пробел",
        0x21 => "Page Up",
        0x22 => "Page Down",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "Стрелка влево",
        0x26 => "Стрелка вверх",
        0x27 => "Стрелка вправо",
        0x28 => "Стрелка вниз",
        0x2C => "Print Screen",
        0x2D => "Insert",
        0x2E => "Delete",
        0x5B => "Левый Win",
        0x5C => "Правый Win",
        0x5D => "Меню",
        0x6A => "Num *",
        0x6B => "Num +",
        0x6D => "Num -",
        0x6E => "Num .",
        0x6F => "Num /",
        0x90 => "Num Lock",
        0x91 => "Scroll Lock",
        0xA0 => "Левый Shift",
        0xA1 => "Правый Shift",
        0xA2 => "Левый Ctrl",
        0xA3 => "Правый Ctrl",
        0xA4 => "Левый Alt",
        0xA5 => "Правый Alt",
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
        _ => return format!("Клавиша {vk:#04X}"),
    };
    name.to_string()
}

fn input_name(input: Input) -> String {
    match input {
        Input::Key(vk) => key_name(vk),
        Input::Mouse(MouseButton::Left) => "Левая кнопка мыши".into(),
        Input::Mouse(MouseButton::Right) => "Правая кнопка мыши".into(),
        Input::Mouse(MouseButton::Middle) => "Средняя кнопка мыши".into(),
        Input::Mouse(MouseButton::X1) => "Боковая кнопка мыши 1".into(),
        Input::Mouse(MouseButton::X2) => "Боковая кнопка мыши 2".into(),
        Input::WheelUp => "Колесо вверх".into(),
        Input::WheelDown => "Колесо вниз".into(),
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<String> = self.0.iter().map(|&i| input_name(i)).collect();
        f.write_str(&names.join(" + "))
    }
}
